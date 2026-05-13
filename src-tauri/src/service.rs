use std::{
    collections::{HashMap, VecDeque},
    io::{self, ErrorKind},
    net::{SocketAddr, TcpListener, TcpStream, ToSocketAddrs},
    path::Path,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

use anyhow::Result;
use chrono::{Local, Utc};
use rand::Rng;
use regex::Regex;
use reqwest::{blocking::Client, Proxy};
use uuid::Uuid;

use crate::{
    fetch_engine::{fetch_source, load_sources},
    models::{
        ActiveGatewayInfo, AdminDashboard, ApiKeyInfo, AppLogEntry, CountInfo, CreatedApiKey,
        LeaseAndTestResult, LeaseCandidate, LeaseGatewayInfo, LeaseInfo, LeaseStats, ProxyRecord,
        ReportEventLog,
    },
    settings::Settings,
    store::SQLiteStore,
};

struct GatewayHandle {
    lease_id: String,
    client_id: String,
    target_host: String,
    lease_until: i64,
    local_host: String,
    local_port: u16,
    upstream_proxy: String,
    stop_flag: Arc<AtomicBool>,
    handle: JoinHandle<()>,
}

pub struct ProxyService {
    settings: Settings,
    store: Arc<SQLiteStore>,
    fetch_client: Client,
    fetch_scheduler: Mutex<Option<(JoinHandle<()>, Arc<AtomicBool>)>>,
    check_scheduler: Mutex<Option<(JoinHandle<()>, Arc<AtomicBool>)>>,
    gateways: Mutex<HashMap<String, GatewayHandle>>,
    ip_port_re: Regex,
}

impl ProxyService {
    pub fn new(settings: Settings, sqlite_path: &Path, sources_path: &Path) -> Result<Self> {
        if let Some(parent) = sqlite_path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let store = Arc::new(SQLiteStore::new(sqlite_path.to_string_lossy().as_ref())?);
        store.ensure_bootstrap_api_key(&settings.api_key, settings.rate_limit_per_minute)?;

        let fetch_client = Client::builder()
            .danger_accept_invalid_certs(true)
            .user_agent("proxy-pool-tauri/0.1")
            .build()?;

        let mut s = settings;
        s.sqlite_path = sqlite_path.to_string_lossy().to_string();
        s.sources_file = sources_path.to_string_lossy().to_string();

        Ok(Self {
            settings: s,
            store,
            fetch_client,
            fetch_scheduler: Mutex::new(None),
            check_scheduler: Mutex::new(None),
            gateways: Mutex::new(HashMap::new()),
            ip_port_re: Regex::new(r"^(.*:.*@)?\d{1,3}(?:\.\d{1,3}){3}:\d{1,5}$")?,
        })
    }

    pub fn fetch_once(&self) -> Result<usize> {
        let checked_at = Local::now().format("%Y-%m-%d %H:%M:%S").to_string();
        let now_ts = Self::now_ts();
        let mut fetched = HashMap::<String, (String, String)>::new();
        for source in load_sources(&self.settings.sources_file)? {
            if let Ok(items) = fetch_source(&self.fetch_client, &source) {
                for proxy in items {
                    let value = proxy.trim();
                    if self.ip_port_re.is_match(value) {
                        fetched
                            .entry(value.to_string())
                            .and_modify(|(existing_source, existing_tier)| {
                                if !existing_source.contains(&source.id) {
                                    existing_source.push('/');
                                    existing_source.push_str(&source.id);
                                }
                                if source.tier == "paid" {
                                    *existing_tier = "paid".to_string();
                                }
                            })
                            .or_insert_with(|| (source.id.clone(), source.tier.clone()));
                    }
                }
            }
        }

        if fetched.is_empty() {
            return Ok(0);
        }

        let targets = Self::normalize_validation_targets(self.store.list_validation_targets()?);
        let proxies = fetched.keys().cloned().collect::<Vec<_>>();
        let check_results =
            Self::run_check_parallel_with_targets(proxies, self.settings.verify_timeout_secs, &targets);

        let mut upserts = Vec::<(String, String, String)>::new();
        let mut checked = Vec::<(String, bool, bool)>::new();
        let mut logs = Vec::<(String, String, i64)>::new();
        for (proxy, http_ok, https_ok) in check_results {
            let Some((source, tier)) = fetched.remove(&proxy) else {
                continue;
            };
            logs.push((
                "fetch_check".to_string(),
                format!(
                    "proxy={} http={} https={} checked_at={} targets={}",
                    proxy,
                    if http_ok { "ok" } else { "fail" },
                    if https_ok { "ok" } else { "fail" },
                    checked_at,
                    targets.join(",")
                ),
                now_ts,
            ));
            if http_ok {
                upserts.push((proxy.clone(), source, tier));
                checked.push((proxy, http_ok, https_ok));
            }
        }

        self.store.upsert_proxies_batch(&upserts)?;
        self.store.update_check_results_batch(&checked_at, &checked)?;
        let _ = self.store.append_logs_batch(&logs)?;
        Ok(upserts.len())
    }

    pub fn check_once(&self) -> Result<usize> {
        let checked_at = Local::now().format("%Y-%m-%d %H:%M:%S").to_string();
        let now_ts = Self::now_ts();
        let targets = Self::normalize_validation_targets(self.store.list_validation_targets()?);
        let proxies = self.store.list_for_check()?;
        let staged =
            Self::run_check_parallel_with_targets(proxies, self.settings.verify_timeout_secs, &targets);
        self.store
            .update_check_results_batch(&checked_at, &staged)?;

        let log_entries: Vec<(String, String, i64)> = staged
            .iter()
            .map(|(proxy, http_ok, https_ok)| {
                (
                    "check".to_string(),
                    format!(
                        "proxy={} http={} https={} checked_at={}",
                        proxy,
                        if *http_ok { "ok" } else { "fail" },
                        if *https_ok { "ok" } else { "fail" },
                        checked_at
                    ),
                    now_ts,
                )
            })
            .collect();
        let _ = self.store.append_logs_batch(&log_entries)?;
        self.store.delete_failed(self.settings.max_fail_count)?;
        Ok(staged.len())
    }

    fn acquire_proxy(&self, require_https: bool, pop: bool) -> Result<Option<ProxyRecord>> {
        if self.store.count()?.total < self.settings.pool_size_min {
            let _ = self.fetch_once();
            let _ = self.check_once();
        }

        let item = self.store.get_random_proxy(require_https)?;
        if pop {
            if let Some(v) = item.as_ref() {
                let _ = self.store.delete_proxy(&v.proxy)?;
            }
        }
        Ok(item)
    }

    pub fn get_proxy(&self, require_https: bool) -> Result<Option<ProxyRecord>> {
        self.acquire_proxy(require_https, false)
    }

    pub fn pop_proxy(&self, require_https: bool) -> Result<Option<ProxyRecord>> {
        self.acquire_proxy(require_https, true)
    }

    pub fn get_all(&self, require_https: bool) -> Result<Vec<ProxyRecord>> {
        self.store.get_all(require_https)
    }

    pub fn delete_proxy(&self, proxy: &str) -> Result<bool> {
        self.store.delete_proxy(proxy)
    }

    pub fn delete_all_proxies(&self) -> Result<usize> {
        self.store.delete_all_proxies()
    }

    pub fn count(&self) -> Result<CountInfo> {
        self.store.count()
    }

    fn now_ts() -> i64 {
        Utc::now().timestamp()
    }

    fn compute_weight(item: &LeaseCandidate) -> f64 {
        let success_rate = if item.total_count > 0 {
            (item.success_count as f64) / (item.total_count as f64)
        } else {
            0.5
        };
        let latency_penalty = (item.avg_latency_ms / 200.0).min(20.0);
        let weight = item.score + (success_rate * 40.0)
            - ((item.fail_streak as f64) * 10.0)
            - latency_penalty;
        weight.max(1.0)
    }

    fn weighted_pick<'a>(items: &'a [LeaseCandidate]) -> Option<&'a LeaseCandidate> {
        if items.is_empty() {
            return None;
        }
        let total_weight: f64 = items.iter().map(Self::compute_weight).sum();
        if total_weight <= 0.0 {
            return items.first();
        }

        let mut target = rand::rng().random_range(0.0..total_weight);
        for item in items {
            let w = Self::compute_weight(item);
            if target < w {
                return Some(item);
            }
            target -= w;
        }
        items.last()
    }

    pub fn lease_proxy(
        &self,
        client_id: &str,
        target_host: &str,
        require_https: bool,
        lease_ttl_sec: i64,
    ) -> Result<Option<LeaseInfo>> {
        let now_ts = Self::now_ts();

        if self.store.count()?.total < self.settings.pool_size_min {
            let _ = self.fetch_once();
            let _ = self.check_once();
        }

        let candidates = self.store.list_lease_candidates(require_https, now_ts)?;
        if candidates.is_empty() {
            return Ok(None);
        }

        let attempts = candidates.len().min(5);
        for _ in 0..attempts {
            let Some(picked) = Self::weighted_pick(&candidates) else {
                return Ok(None);
            };
            if let Some((lease_id, lease_until)) =
                self.store
                    .try_acquire_lease(&picked.proxy, client_id, lease_ttl_sec, now_ts)?
            {
                return Ok(Some(LeaseInfo {
                    lease_id,
                    proxy: picked.proxy.clone(),
                    lease_until,
                    client_id: client_id.to_string(),
                    target_host: target_host.to_string(),
                    require_https,
                    sticky_hit: false,
                }));
            }
        }

        Ok(None)
    }

    pub fn release_lease(&self, lease_id: &str, client_id: &str) -> Result<bool> {
        self.stop_gateway_by_lease_id(lease_id);
        self.store.release_lease(lease_id, client_id)
    }

    pub fn create_lease_gateway(
        &self,
        client_id: &str,
        target_host: &str,
        require_https: bool,
        lease_ttl_sec: i64,
        preferred_port: Option<u16>,
    ) -> Result<Option<LeaseGatewayInfo>> {
        let Some(lease) = self.lease_proxy(client_id, target_host, require_https, lease_ttl_sec)? else {
            return Ok(None);
        };

        let bind_addr = SocketAddr::from(([127, 0, 0, 1], preferred_port.unwrap_or(0)));
        let listener = match TcpListener::bind(bind_addr) {
            Ok(v) => v,
            Err(err) => {
                let _ = self.release_lease(&lease.lease_id, client_id);
                return Err(err.into());
            }
        };
        listener.set_nonblocking(true)?;
        let local_addr = listener.local_addr()?;
        let local_port = local_addr.port();
        let local_host = "127.0.0.1".to_string();
        let upstream_addr = Self::upstream_socket_addr(&lease.proxy);
        let lease_id = lease.lease_id.clone();
        let client = client_id.to_string();
        let target = target_host.to_string();
        let lease_until = lease.lease_until;
        let lease_id_for_worker = lease_id.clone();
        let client_for_worker = client.clone();
        let upstream_for_worker = upstream_addr.clone();
        let store = Arc::clone(&self.store);
        let stop_flag = Arc::new(AtomicBool::new(false));
        let stop_flag_worker = Arc::clone(&stop_flag);

        let handle = thread::spawn(move || {
            let now_ts = Utc::now().timestamp();
            let _ = store.append_log(
                "gateway",
                &format!(
                    "started lease_id={} client_id={} local=127.0.0.1:{} upstream={}",
                    lease_id_for_worker, client_for_worker, local_port, upstream_for_worker
                ),
                now_ts,
            );
            while !stop_flag_worker.load(Ordering::Relaxed) {
                let now = Utc::now().timestamp();
                match store.is_lease_active(&lease_id_for_worker, &client_for_worker, now) {
                    Ok(true) => {}
                    Ok(false) => {
                        let _ = store.append_log(
                            "gateway",
                            &format!(
                                "stopped lease_id={} reason=lease_inactive local_port={}",
                                lease_id_for_worker, local_port
                            ),
                            now,
                        );
                        break;
                    }
                    Err(err) => {
                        let _ = store.append_log(
                            "gateway",
                            &format!(
                                "stopped lease_id={} reason=lease_check_error err={}",
                                lease_id_for_worker, err
                            ),
                            now,
                        );
                        break;
                    }
                }

                match listener.accept() {
                    Ok((stream, _addr)) => {
                        let upstream = upstream_for_worker.clone();
                        let log_store = Arc::clone(&store);
                        let lease_for_conn = lease_id_for_worker.clone();
                        thread::spawn(move || {
                            if let Err(err) =
                                Self::proxy_connection(stream, &upstream, Duration::from_secs(10))
                            {
                                let _ = log_store.append_log(
                                    "gateway",
                                    &format!(
                                        "connection_error lease_id={} upstream={} err={}",
                                        lease_for_conn, upstream, err
                                    ),
                                    Utc::now().timestamp(),
                                );
                            }
                        });
                    }
                    Err(err) if err.kind() == ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(50));
                    }
                    Err(err) => {
                        let _ = store.append_log(
                            "gateway",
                            &format!(
                                "stopped lease_id={} reason=accept_error local_port={} err={}",
                                lease_id_for_worker, local_port, err
                            ),
                            now,
                        );
                        break;
                    }
                }
            }
        });

        if let Some(previous) = self
            .gateways
            .lock()
            .expect("gateways mutex poisoned")
            .insert(
                lease.lease_id.clone(),
                GatewayHandle {
                    lease_id: lease_id.clone(),
                    client_id: client.clone(),
                    target_host: target,
                    lease_until,
                    local_host: local_host.clone(),
                    local_port,
                    upstream_proxy: upstream_addr.clone(),
                    stop_flag: Arc::clone(&stop_flag),
                    handle,
                },
            )
        {
            previous.stop_flag.store(true, Ordering::Relaxed);
            let _ = previous.handle.join();
        }

        Ok(Some(LeaseGatewayInfo {
            lease,
            local_host,
            local_port,
            proxy_url: format!("http://127.0.0.1:{local_port}"),
        }))
    }

    pub fn list_active_gateways(&self) -> Result<Vec<ActiveGatewayInfo>> {
        let mut to_stop = Vec::<GatewayHandle>::new();
        {
            let mut guard = self.gateways.lock().expect("gateways mutex poisoned");
            let mut remove_keys = Vec::<String>::new();
            let now = Self::now_ts();
            for (lease_id, item) in guard.iter() {
                let should_remove = item.handle.is_finished()
                    || !self
                        .store
                        .is_lease_active(lease_id, &item.client_id, now)
                        .unwrap_or(false);
                if should_remove {
                    remove_keys.push(lease_id.clone());
                }
            }
            for key in remove_keys {
                if let Some(item) = guard.remove(&key) {
                    to_stop.push(item);
                }
            }
        }
        for item in to_stop {
            item.stop_flag.store(true, Ordering::Relaxed);
            let _ = item.handle.join();
        }

        let guard = self.gateways.lock().expect("gateways mutex poisoned");
        let out = guard
            .values()
            .map(|item| ActiveGatewayInfo {
                lease_id: item.lease_id.clone(),
                client_id: item.client_id.clone(),
                target_host: item.target_host.clone(),
                lease_until: item.lease_until,
                local_host: item.local_host.clone(),
                local_port: item.local_port,
                proxy_url: format!("http://{}:{}", item.local_host, item.local_port),
                upstream_proxy: item.upstream_proxy.clone(),
            })
            .collect::<Vec<_>>();
        Ok(out)
    }

    pub fn lease_and_test(
        &self,
        client_id: &str,
        target_host: &str,
        require_https: bool,
        lease_ttl_sec: i64,
        auto_report: bool,
    ) -> Result<Option<LeaseAndTestResult>> {
        let Some(lease) = self.lease_proxy(client_id, target_host, require_https, lease_ttl_sec)? else {
            return Ok(None);
        };

        let tested_url = Self::normalize_target_url(target_host);
        let started_at = Instant::now();
        let mut status_code = None;
        let mut error = None;

        let proxy = match Proxy::all(format!("http://{}", lease.proxy)) {
            Ok(v) => v,
            Err(err) => {
                let latency_ms = started_at.elapsed().as_millis() as i64;
                let reason = err.to_string();
                if auto_report {
                    let _ = self.report_lease(&lease.lease_id, client_id, "fail", latency_ms)?;
                }
                return Ok(Some(LeaseAndTestResult {
                    lease: Some(lease),
                    tested_url,
                    result: "fail".to_string(),
                    success: false,
                    latency_ms,
                    status_code,
                    error: Some(reason),
                    reported: auto_report,
                }));
            }
        };

        let client = Client::builder()
            .proxy(proxy)
            .danger_accept_invalid_certs(true)
            .timeout(Duration::from_secs(self.settings.verify_timeout_secs))
            .build()?;

        let request_result = client.get(&tested_url).send();
        let latency_ms = started_at.elapsed().as_millis() as i64;

        let (result, success) = match request_result {
            Ok(resp) => {
                let code = resp.status().as_u16();
                status_code = Some(code);
                if resp.status().is_success() {
                    ("success".to_string(), true)
                } else if code == 403 {
                    ("forbidden".to_string(), false)
                } else if code == 429 {
                    ("ban".to_string(), false)
                } else {
                    ("fail".to_string(), false)
                }
            }
            Err(err) => {
                error = Some(err.to_string());
                if err.is_timeout() {
                    ("timeout".to_string(), false)
                } else {
                    ("fail".to_string(), false)
                }
            }
        };

        let reported = if auto_report {
            self.report_lease(&lease.lease_id, client_id, &result, latency_ms)?
        } else {
            false
        };

        Ok(Some(LeaseAndTestResult {
            lease: Some(lease),
            tested_url,
            result,
            success,
            latency_ms,
            status_code,
            error,
            reported,
        }))
    }

    pub fn report_lease(
        &self,
        lease_id: &str,
        client_id: &str,
        result: &str,
        latency_ms: i64,
    ) -> Result<bool> {
        let Some(proxy) = self.store.get_lease_proxy(lease_id, client_id)? else {
            return Ok(false);
        };

        let now_ts = Self::now_ts();
        let key = result.trim().to_lowercase();
        let (success, cooldown_seconds, fail_count_delta, _target_cooldown_seconds) =
            Self::report_policy(&key, &self.settings);

        self.store.apply_report(
            &proxy,
            "",
            &key,
            success,
            latency_ms,
            cooldown_seconds,
            fail_count_delta,
            now_ts,
        )?;

        let summary = format!(
            "proxy={} target={} result={} latency_ms={}",
            proxy, "", key, latency_ms
        );
        let _ = self.store.append_log("report", &summary, now_ts);

        Ok(true)
    }

    fn report_policy(result: &str, settings: &Settings) -> (bool, i64, i64, i64) {
        match result {
            "ban" => (false, 1800, 2, settings.target_cooldown_ban),
            "forbidden" => (false, 1800, 2, settings.target_cooldown_forbidden),
            "timeout" => (false, 300, 1, settings.target_cooldown_timeout),
            "success" => (true, 0, -1, 0),
            _ => (false, 120, 1, settings.target_cooldown_fail),
        }
    }

    fn normalize_target_url(target_host: &str) -> String {
        let target = target_host.trim();
        if target.starts_with("http://") || target.starts_with("https://") {
            target.to_string()
        } else if target.is_empty() {
            "https://example.com".to_string()
        } else {
            format!("https://{}", target)
        }
    }

    pub fn lease_stats(&self) -> Result<LeaseStats> {
        self.store.lease_stats(Self::now_ts())
    }

    pub fn is_target_cooling(&self, target_host: &str) -> Result<bool> {
        self.store.is_target_cooling(target_host, Self::now_ts())
    }

    pub fn has_any_api_key(&self) -> Result<bool> {
        self.store.has_any_api_key()
    }

    pub fn validate_api_key(&self, raw_key: &str, client_id: &str) -> Result<Option<ApiKeyInfo>> {
        let Some(info) = self.store.get_api_key(raw_key)? else {
            return Ok(None);
        };
        if !info.bound_client_id.is_empty()
            && !client_id.is_empty()
            && info.bound_client_id != client_id
        {
            return Ok(None);
        }
        Ok(Some(info))
    }

    pub fn create_api_key(
        &self,
        name: &str,
        rate_limit_per_minute: i64,
        bound_client_id: &str,
    ) -> Result<CreatedApiKey> {
        let key_id = Uuid::new_v4().simple().to_string();
        let raw_key = format!("pp_{}{}", Uuid::new_v4().simple(), Uuid::new_v4().simple());
        let final_name = if name.trim().is_empty() { "user" } else { name };

        self.store.create_api_key(
            &key_id,
            &raw_key,
            final_name,
            Self::now_ts(),
            rate_limit_per_minute.max(0),
            bound_client_id,
        )?;

        Ok(CreatedApiKey {
            id: key_id,
            name: final_name.to_string(),
            api_key: raw_key,
            rate_limit_per_minute: rate_limit_per_minute.max(0),
            bound_client_id: bound_client_id.to_string(),
        })
    }

    pub fn list_api_keys(&self) -> Result<Vec<ApiKeyInfo>> {
        self.store.list_api_keys()
    }

    pub fn revoke_api_key(&self, key_id: &str) -> Result<bool> {
        self.store.revoke_api_key(key_id)
    }

    pub fn admin_dashboard(&self) -> Result<AdminDashboard> {
        self.store.admin_dashboard(Self::now_ts())
    }

    pub fn list_report_events(&self, limit: i64) -> Result<Vec<ReportEventLog>> {
        self.store.list_report_events(limit)
    }

    pub fn list_app_logs(&self, limit: i64) -> Result<Vec<AppLogEntry>> {
        self.store.list_app_logs(limit)
    }

    pub fn list_validation_targets(&self) -> Result<Vec<String>> {
        let targets = self.store.list_validation_targets()?;
        Ok(Self::normalize_validation_targets(targets))
    }

    pub fn replace_validation_targets(&self, targets: Vec<String>) -> Result<usize> {
        let normalized = Self::normalize_validation_targets(targets);
        self.store.replace_validation_targets(&normalized)
    }

    pub fn start_fetch_scheduler(&self) -> bool {
        let mut guard = self
            .fetch_scheduler
            .lock()
            .expect("fetch scheduler mutex poisoned");
        if guard.is_some() {
            return false;
        }

        let stop_flag = Arc::new(AtomicBool::new(false));
        let stop_flag_clone = Arc::clone(&stop_flag);
        let settings = self.settings.clone();
        let store = Arc::clone(&self.store);
        let fetch_client = self.fetch_client.clone();
        let ip_port_re = self.ip_port_re.clone();

        let handle = thread::spawn(move || {
            while !stop_flag_clone.load(Ordering::Relaxed) {
                if let Ok(sources) = load_sources(&settings.sources_file) {
                    let checked_at = Local::now().format("%Y-%m-%d %H:%M:%S").to_string();
                    let now_ts = Utc::now().timestamp();
                    let targets = Self::normalize_validation_targets(
                        store.list_validation_targets().unwrap_or_default(),
                    );
                    let mut fetched = HashMap::<String, (String, String)>::new();
                    for source in sources {
                        if let Ok(items) = fetch_source(&fetch_client, &source) {
                            for proxy in items {
                                let value = proxy.trim();
                                if ip_port_re.is_match(value) {
                                    fetched
                                        .entry(value.to_string())
                                        .and_modify(|(existing_source, existing_tier)| {
                                            if !existing_source.contains(&source.id) {
                                                existing_source.push('/');
                                                existing_source.push_str(&source.id);
                                            }
                                            if source.tier == "paid" {
                                                *existing_tier = "paid".to_string();
                                            }
                                        })
                                        .or_insert_with(|| (source.id.clone(), source.tier.clone()));
                                }
                            }
                        }
                    }
                    let proxies = fetched.keys().cloned().collect::<Vec<_>>();
                    let check_results = Self::run_check_parallel_with_targets(
                        proxies,
                        settings.verify_timeout_secs,
                        &targets,
                    );
                    let mut upserts = Vec::<(String, String, String)>::new();
                    let mut checked = Vec::<(String, bool, bool)>::new();
                    let mut logs = Vec::<(String, String, i64)>::new();
                    for (proxy, http_ok, https_ok) in check_results {
                        let Some((source, tier)) = fetched.remove(&proxy) else {
                            continue;
                        };
                        logs.push((
                            "fetch_check".to_string(),
                            format!(
                                "proxy={} http={} https={} checked_at={} targets={}",
                                proxy,
                                if http_ok { "ok" } else { "fail" },
                                if https_ok { "ok" } else { "fail" },
                                checked_at,
                                targets.join(",")
                            ),
                            now_ts,
                        ));
                        if http_ok {
                            upserts.push((proxy.clone(), source, tier));
                            checked.push((proxy, http_ok, https_ok));
                        }
                    }
                    let _ = store.upsert_proxies_batch(&upserts);
                    let _ = store.update_check_results_batch(&checked_at, &checked);
                    let _ = store.append_logs_batch(&logs);
                }
                thread::sleep(Duration::from_secs(settings.fetch_interval.max(1)));
            }
        });

        *guard = Some((handle, stop_flag));
        true
    }

    pub fn stop_fetch_scheduler(&self) -> bool {
        let mut guard = self
            .fetch_scheduler
            .lock()
            .expect("fetch scheduler mutex poisoned");
        if let Some((handle, stop_flag)) = guard.take() {
            stop_flag.store(true, Ordering::Relaxed);
            let _ = handle.join();
            return true;
        }
        false
    }

    pub fn start_check_scheduler(&self) -> bool {
        let mut guard = self
            .check_scheduler
            .lock()
            .expect("check scheduler mutex poisoned");
        if guard.is_some() {
            return false;
        }

        let stop_flag = Arc::new(AtomicBool::new(false));
        let stop_flag_clone = Arc::clone(&stop_flag);
        let settings = self.settings.clone();
        let store = Arc::clone(&self.store);

        let handle = thread::spawn(move || {
            while !stop_flag_clone.load(Ordering::Relaxed) {
                let checked_at = Local::now().format("%Y-%m-%d %H:%M:%S").to_string();
                let now_ts = Utc::now().timestamp();
                if let Ok(proxies) = store.list_for_check() {
                    let targets = Self::normalize_validation_targets(
                        store.list_validation_targets().unwrap_or_default(),
                    );
                    let staged = Self::run_check_parallel_with_targets(
                        proxies,
                        settings.verify_timeout_secs,
                        &targets,
                    );
                    let _ = store.update_check_results_batch(&checked_at, &staged);
                    let logs: Vec<(String, String, i64)> = staged
                        .iter()
                        .map(|(proxy, http_ok, https_ok)| {
                            (
                                "check".to_string(),
                                format!(
                                    "proxy={} http={} https={} checked_at={}",
                                    proxy,
                                    if *http_ok { "ok" } else { "fail" },
                                    if *https_ok { "ok" } else { "fail" },
                                    checked_at
                                ),
                                now_ts,
                            )
                        })
                        .collect();
                    let _ = store.append_logs_batch(&logs);
                }
                let _ = store.delete_failed(settings.max_fail_count);
                thread::sleep(Duration::from_secs(settings.check_interval.max(1)));
            }
        });

        *guard = Some((handle, stop_flag));
        true
    }

    pub fn stop_check_scheduler(&self) -> bool {
        let mut guard = self
            .check_scheduler
            .lock()
            .expect("check scheduler mutex poisoned");
        if let Some((handle, stop_flag)) = guard.take() {
            stop_flag.store(true, Ordering::Relaxed);
            let _ = handle.join();
            return true;
        }
        false
    }

    pub fn start_scheduler(&self) -> bool {
        let started_fetch = self.start_fetch_scheduler();
        let started_check = self.start_check_scheduler();
        started_fetch || started_check
    }

    pub fn stop_scheduler(&self) -> bool {
        let stopped_fetch = self.stop_fetch_scheduler();
        let stopped_check = self.stop_check_scheduler();
        stopped_fetch || stopped_check
    }

    fn probe_with_proxy(proxy: &str, url: &str, verify_cert: bool, timeout_secs: u64) -> bool {
        let http_proxy = match Proxy::all(format!("http://{proxy}")) {
            Ok(v) => v,
            Err(_) => return false,
        };
        let client = match Client::builder()
            .proxy(http_proxy)
            .danger_accept_invalid_certs(!verify_cert)
            .timeout(Duration::from_secs(timeout_secs))
            .build()
        {
            Ok(v) => v,
            Err(_) => return false,
        };
        match client.head(url).send() {
            Ok(resp) => resp.status().is_success(),
            Err(_) => false,
        }
    }

    fn upstream_socket_addr(proxy: &str) -> String {
        proxy
            .rsplit('@')
            .next()
            .unwrap_or(proxy)
            .trim()
            .to_string()
    }

    fn resolve_upstream_addr(upstream: &str) -> io::Result<SocketAddr> {
        upstream
            .to_socket_addrs()?
            .next()
            .ok_or_else(|| io::Error::new(ErrorKind::InvalidInput, "invalid upstream address"))
    }

    fn proxy_connection(
        inbound: TcpStream,
        upstream: &str,
        timeout: Duration,
    ) -> io::Result<()> {
        let upstream_addr = Self::resolve_upstream_addr(upstream)?;
        let outbound = TcpStream::connect_timeout(&upstream_addr, timeout)?;
        inbound.set_nodelay(true).ok();
        outbound.set_nodelay(true).ok();

        let mut in_read = inbound.try_clone()?;
        let mut out_write = outbound.try_clone()?;
        let a = thread::spawn(move || io::copy(&mut in_read, &mut out_write));
        let mut out_read = outbound;
        let mut in_write = inbound;
        let b = thread::spawn(move || io::copy(&mut out_read, &mut in_write));

        let _ = a.join();
        let _ = b.join();
        Ok(())
    }

    fn stop_gateway_by_lease_id(&self, lease_id: &str) {
        let gateway = self
            .gateways
            .lock()
            .expect("gateways mutex poisoned")
            .remove(lease_id);
        if let Some(handle) = gateway {
            handle.stop_flag.store(true, Ordering::Relaxed);
            let _ = handle.handle.join();
        }
    }

    fn run_check_parallel_with_targets(
        proxies: Vec<String>,
        timeout_secs: u64,
        targets: &[String],
    ) -> Vec<(String, bool, bool)> {
        if proxies.is_empty() {
            return Vec::new();
        }
        let http_targets = targets
            .iter()
            .filter(|v| v.starts_with("http://"))
            .cloned()
            .collect::<Vec<_>>();
        let https_targets = targets
            .iter()
            .filter(|v| v.starts_with("https://"))
            .cloned()
            .collect::<Vec<_>>();

        let worker_count = std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(4)
            .min(32)
            .max(1);
        let queue = Arc::new(Mutex::new(VecDeque::from(proxies)));
        let results = Arc::new(Mutex::new(Vec::<(String, bool, bool)>::new()));

        let mut handles = Vec::new();
        for _ in 0..worker_count {
            let queue_ref = Arc::clone(&queue);
            let results_ref = Arc::clone(&results);
            let http_ref = http_targets.clone();
            let https_ref = https_targets.clone();
            handles.push(thread::spawn(move || loop {
                let maybe_proxy = {
                    let mut guard = queue_ref.lock().expect("check queue mutex poisoned");
                    guard.pop_front()
                };
                let Some(proxy) = maybe_proxy else {
                    break;
                };
                let http_ok = http_ref
                    .iter()
                    .any(|url| Self::probe_with_proxy(&proxy, url, true, timeout_secs));
                let https_ok = if http_ok {
                    https_ref
                        .iter()
                        .any(|url| Self::probe_with_proxy(&proxy, url, false, timeout_secs))
                } else {
                    false
                };
                let mut guard = results_ref.lock().expect("check result mutex poisoned");
                guard.push((proxy, http_ok, https_ok));
            }));
        }
        for handle in handles {
            let _ = handle.join();
        }
        let mut guard = results.lock().expect("check result mutex poisoned");
        std::mem::take(&mut *guard)
    }

    fn normalize_validation_targets(targets: Vec<String>) -> Vec<String> {
        let mut normalized = targets
            .into_iter()
            .map(|v| v.trim().to_string())
            .filter(|v| v.starts_with("http://") || v.starts_with("https://"))
            .collect::<Vec<_>>();
        if !normalized.iter().any(|v| v.starts_with("http://")) {
            normalized.push("http://httpbin.org".to_string());
        }
        if !normalized.iter().any(|v| v.starts_with("https://")) {
            normalized.push("https://www.qq.com".to_string());
        }
        normalized.sort();
        normalized.dedup();
        normalized
    }
}

#[cfg(test)]
mod tests {
    use super::ProxyService;
    use crate::settings::Settings;

    #[test]
    fn report_policy_matches_expected_cooldown_and_penalty() {
        let settings = Settings::default();

        let ban = ProxyService::report_policy("ban", &settings);
        assert_eq!(ban, (false, 1800, 2, settings.target_cooldown_ban));

        let forbidden = ProxyService::report_policy("forbidden", &settings);
        assert_eq!(
            forbidden,
            (false, 1800, 2, settings.target_cooldown_forbidden)
        );

        let timeout = ProxyService::report_policy("timeout", &settings);
        assert_eq!(timeout, (false, 300, 1, settings.target_cooldown_timeout));

        let success = ProxyService::report_policy("success", &settings);
        assert_eq!(success, (true, 0, -1, 0));

        let other = ProxyService::report_policy("fail", &settings);
        assert_eq!(other, (false, 120, 1, settings.target_cooldown_fail));
    }
}
