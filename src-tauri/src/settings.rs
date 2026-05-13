use std::{env, path::PathBuf};

#[derive(Debug, Clone)]
pub struct Settings {
    pub sqlite_path: String,
    pub sources_file: String,
    pub fetch_interval: u64,
    pub check_interval: u64,
    pub verify_timeout_secs: u64,
    pub max_fail_count: i64,
    pub pool_size_min: i64,
    pub api_key: String,
    pub rate_limit_per_minute: i64,
    pub target_cooldown_ban: i64,
    pub target_cooldown_forbidden: i64,
    pub target_cooldown_timeout: i64,
    pub target_cooldown_fail: i64,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            sqlite_path: "data/proxy_pool.sqlite3".to_string(),
            sources_file: "sources.json".to_string(),
            fetch_interval: 240,
            check_interval: 120,
            verify_timeout_secs: 10,
            max_fail_count: 0,
            pool_size_min: 20,
            api_key: String::new(),
            rate_limit_per_minute: 120,
            target_cooldown_ban: 300,
            target_cooldown_forbidden: 300,
            target_cooldown_timeout: 120,
            target_cooldown_fail: 60,
        }
    }
}

impl Settings {
    pub fn from_env() -> Self {
        let defaults = Self::default();
        Self {
            sqlite_path: env::var("SQLITE_PATH").unwrap_or(defaults.sqlite_path),
            sources_file: env::var("SOURCES_FILE").unwrap_or(defaults.sources_file),
            fetch_interval: env::var("FETCH_INTERVAL")
                .ok()
                .and_then(|v| v.parse::<u64>().ok())
                .map(|v| v.max(10))
                .unwrap_or(defaults.fetch_interval),
            check_interval: env::var("CHECK_INTERVAL")
                .ok()
                .and_then(|v| v.parse::<u64>().ok())
                .map(|v| v.max(10))
                .unwrap_or(defaults.check_interval),
            verify_timeout_secs: env::var("VERIFY_TIMEOUT")
                .ok()
                .and_then(|v| v.parse::<u64>().ok())
                .map(|v| v.max(1))
                .unwrap_or(defaults.verify_timeout_secs),
            max_fail_count: env::var("MAX_FAIL_COUNT")
                .ok()
                .and_then(|v| v.parse::<i64>().ok())
                .map(|v| v.max(0))
                .unwrap_or(defaults.max_fail_count),
            pool_size_min: env::var("POOL_SIZE_MIN")
                .ok()
                .and_then(|v| v.parse::<i64>().ok())
                .map(|v| v.max(0))
                .unwrap_or(defaults.pool_size_min),
            api_key: env::var("API_KEY").unwrap_or(defaults.api_key),
            rate_limit_per_minute: env::var("RATE_LIMIT_PER_MINUTE")
                .ok()
                .and_then(|v| v.parse::<i64>().ok())
                .map(|v| v.max(1))
                .unwrap_or(defaults.rate_limit_per_minute),
            target_cooldown_ban: env::var("TARGET_COOLDOWN_BAN")
                .ok()
                .and_then(|v| v.parse::<i64>().ok())
                .map(|v| v.max(0))
                .unwrap_or(defaults.target_cooldown_ban),
            target_cooldown_forbidden: env::var("TARGET_COOLDOWN_FORBIDDEN")
                .ok()
                .and_then(|v| v.parse::<i64>().ok())
                .map(|v| v.max(0))
                .unwrap_or(defaults.target_cooldown_forbidden),
            target_cooldown_timeout: env::var("TARGET_COOLDOWN_TIMEOUT")
                .ok()
                .and_then(|v| v.parse::<i64>().ok())
                .map(|v| v.max(0))
                .unwrap_or(defaults.target_cooldown_timeout),
            target_cooldown_fail: env::var("TARGET_COOLDOWN_FAIL")
                .ok()
                .and_then(|v| v.parse::<i64>().ok())
                .map(|v| v.max(0))
                .unwrap_or(defaults.target_cooldown_fail),
        }
    }

    pub fn resolved_sqlite_path(&self, app_data_dir: &PathBuf) -> PathBuf {
        let p = PathBuf::from(&self.sqlite_path);
        if p.is_absolute() {
            p
        } else {
            app_data_dir.join(p)
        }
    }

    pub fn resolved_sources_path(&self, resource_dir: &PathBuf) -> PathBuf {
        let p = PathBuf::from(&self.sources_file);
        if p.is_absolute() {
            p
        } else {
            resource_dir.join(p)
        }
    }
}
