use std::{
    collections::{HashMap, HashSet},
    sync::Mutex,
    time::Duration,
};

use anyhow::Result;
use rand::Rng;
use rusqlite::{params, Connection, OptionalExtension};
use sha2::{Digest, Sha256};
use uuid::Uuid;

use crate::models::{
    AdminDashboard, ApiKeyInfo, AppLogEntry, CountInfo, LeaseCandidate, LeaseStats, ProxyRecord, ReportEventLog, RiskyProxy,
};

pub struct SQLiteStore {
    conn: Mutex<Connection>,
}

impl SQLiteStore {
    pub fn new(db_path: &str) -> Result<Self> {
        let mut conn = Connection::open(db_path)?;
        Self::configure_connection(&mut conn, db_path)?;
        let store = Self {
            conn: Mutex::new(conn),
        };
        store.init_schema()?;
        Ok(store)
    }

    fn configure_connection(conn: &mut Connection, db_path: &str) -> Result<()> {
        conn.busy_timeout(Duration::from_secs(5))?;
        conn.execute_batch(
            "
            PRAGMA synchronous = NORMAL;
            PRAGMA temp_store = MEMORY;
            ",
        )?;
        if db_path != ":memory:" && !db_path.contains("mode=memory") {
            conn.execute_batch(
                "
                PRAGMA journal_mode = WAL;
                PRAGMA wal_autocheckpoint = 1000;
                ",
            )?;
        }
        Ok(())
    }

    fn init_schema(&self) -> Result<()> {
        let conn = self.conn.lock().expect("db mutex poisoned");
        conn.execute_batch(
            "
            CREATE TABLE IF NOT EXISTS proxies (
                proxy TEXT PRIMARY KEY,
                https INTEGER NOT NULL DEFAULT 0,
                fail_count INTEGER NOT NULL DEFAULT 0,
                source TEXT NOT NULL DEFAULT '',
                source_tier TEXT NOT NULL DEFAULT 'free',
                last_checked TEXT NOT NULL DEFAULT '',
                score REAL NOT NULL DEFAULT 50.0,
                success_count INTEGER NOT NULL DEFAULT 0,
                total_count INTEGER NOT NULL DEFAULT 0,
                avg_latency_ms REAL NOT NULL DEFAULT 0.0,
                fail_streak INTEGER NOT NULL DEFAULT 0,
                cooldown_until INTEGER NOT NULL DEFAULT 0,
                lease_id TEXT NOT NULL DEFAULT '',
                leased_by TEXT NOT NULL DEFAULT '',
                lease_target_host TEXT NOT NULL DEFAULT '',
                lease_until INTEGER NOT NULL DEFAULT 0
            );

            CREATE TABLE IF NOT EXISTS affinity (
                client_id TEXT NOT NULL,
                target_host TEXT NOT NULL,
                proxy TEXT NOT NULL,
                last_success_at INTEGER NOT NULL DEFAULT 0,
                success_count INTEGER NOT NULL DEFAULT 0,
                PRIMARY KEY (client_id, target_host)
            );

            CREATE TABLE IF NOT EXISTS report_events (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                target_host TEXT NOT NULL DEFAULT '',
                result TEXT NOT NULL,
                created_at INTEGER NOT NULL
            );

            CREATE TABLE IF NOT EXISTS app_logs (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                category TEXT NOT NULL,
                message TEXT NOT NULL,
                created_at INTEGER NOT NULL
            );

            CREATE TABLE IF NOT EXISTS validation_targets (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                url TEXT NOT NULL UNIQUE
            );

            CREATE TABLE IF NOT EXISTS target_cooldown (
                target_host TEXT PRIMARY KEY,
                cooldown_until INTEGER NOT NULL
            );

            CREATE TABLE IF NOT EXISTS api_keys (
                id TEXT PRIMARY KEY,
                name TEXT NOT NULL DEFAULT '',
                key_hash TEXT NOT NULL UNIQUE,
                key_prefix TEXT NOT NULL DEFAULT '',
                enabled INTEGER NOT NULL DEFAULT 1,
                created_at INTEGER NOT NULL,
                rate_limit_per_minute INTEGER NOT NULL DEFAULT 0,
                bound_client_id TEXT NOT NULL DEFAULT ''
            );

            CREATE INDEX IF NOT EXISTS idx_proxies_https_proxy ON proxies(https, proxy);
            CREATE INDEX IF NOT EXISTS idx_proxies_lease_cooldown_https ON proxies(lease_until, cooldown_until, https);
            CREATE INDEX IF NOT EXISTS idx_proxies_lease_id ON proxies(lease_id);
            CREATE INDEX IF NOT EXISTS idx_proxies_risky ON proxies(fail_count DESC, fail_streak DESC, score ASC);
            CREATE INDEX IF NOT EXISTS idx_report_events_created_result ON report_events(created_at, result);
            CREATE INDEX IF NOT EXISTS idx_app_logs_created ON app_logs(created_at DESC, id DESC);
            CREATE INDEX IF NOT EXISTS idx_target_cooldown_until ON target_cooldown(cooldown_until);
            ",
        )?;

        self.ensure_columns(
            &conn,
            vec![
                ("score", "REAL NOT NULL DEFAULT 50.0"),
                ("success_count", "INTEGER NOT NULL DEFAULT 0"),
                ("total_count", "INTEGER NOT NULL DEFAULT 0"),
                ("avg_latency_ms", "REAL NOT NULL DEFAULT 0.0"),
                ("fail_streak", "INTEGER NOT NULL DEFAULT 0"),
                ("cooldown_until", "INTEGER NOT NULL DEFAULT 0"),
                ("lease_id", "TEXT NOT NULL DEFAULT ''"),
                ("leased_by", "TEXT NOT NULL DEFAULT ''"),
                ("lease_target_host", "TEXT NOT NULL DEFAULT ''"),
                ("lease_until", "INTEGER NOT NULL DEFAULT 0"),
                ("source_tier", "TEXT NOT NULL DEFAULT 'free'"),
            ],
        )?;

        conn.execute(
            "INSERT OR IGNORE INTO validation_targets (url) VALUES (?1)",
            params!["http://httpbin.org"],
        )?;
        conn.execute(
            "INSERT OR IGNORE INTO validation_targets (url) VALUES (?1)",
            params!["https://www.qq.com"],
        )?;

        Ok(())
    }

    fn ensure_columns(&self, conn: &Connection, columns: Vec<(&str, &str)>) -> Result<()> {
        let mut stmt = conn.prepare("PRAGMA table_info(proxies)")?;
        let rows = stmt.query_map([], |row| row.get::<_, String>(1))?;
        let mut existing = HashSet::new();
        for row in rows {
            existing.insert(row?);
        }
        for (name, ddl) in columns {
            if !existing.contains(name) {
                conn.execute(&format!("ALTER TABLE proxies ADD COLUMN {name} {ddl}"), [])?;
            }
        }
        Ok(())
    }

    pub fn upsert_proxy(&self, proxy: &str, source: &str, source_tier: &str) -> Result<()> {
        let conn = self.conn.lock().expect("db mutex poisoned");
        conn.execute(
            "
            INSERT INTO proxies (proxy, source, source_tier)
            VALUES (?1, ?2, ?3)
            ON CONFLICT(proxy) DO UPDATE SET
                source = CASE
                    WHEN excluded.source = '' THEN proxies.source
                    WHEN proxies.source = '' THEN excluded.source
                    WHEN instr('/' || proxies.source || '/', '/' || excluded.source || '/') > 0 THEN proxies.source
                    ELSE proxies.source || '/' || excluded.source
                END,
                source_tier = CASE
                    WHEN excluded.source_tier = 'paid' THEN 'paid'
                    ELSE proxies.source_tier
                END
            ",
            params![proxy, source, source_tier],
        )?;
        Ok(())
    }

    pub fn upsert_proxies_batch(&self, items: &[(String, String, String)]) -> Result<usize> {
        if items.is_empty() {
            return Ok(0);
        }
        let mut conn = self.conn.lock().expect("db mutex poisoned");
        let tx = conn.transaction()?;
        let mut stmt = tx.prepare(
            "
            INSERT INTO proxies (proxy, source, source_tier)
            VALUES (?1, ?2, ?3)
            ON CONFLICT(proxy) DO UPDATE SET
                source = CASE
                    WHEN excluded.source = '' THEN proxies.source
                    WHEN proxies.source = '' THEN excluded.source
                    WHEN instr('/' || proxies.source || '/', '/' || excluded.source || '/') > 0 THEN proxies.source
                    ELSE proxies.source || '/' || excluded.source
                END,
                source_tier = CASE
                    WHEN excluded.source_tier = 'paid' THEN 'paid'
                    ELSE proxies.source_tier
                END
            ",
        )?;
        for (proxy, source, source_tier) in items {
            stmt.execute(params![proxy, source, source_tier])?;
        }
        drop(stmt);
        tx.commit()?;
        Ok(items.len())
    }

    pub fn update_check_result(
        &self,
        proxy: &str,
        http_ok: bool,
        https_ok: bool,
        checked_at: &str,
    ) -> Result<()> {
        let conn = self.conn.lock().expect("db mutex poisoned");
        conn.execute(
            "
            UPDATE proxies
            SET
                https = CASE WHEN ?1 THEN ?2 ELSE https END,
                score = CASE
                    WHEN ?1 THEN MIN(100.0, score + 1.0)
                    ELSE MAX(1.0, score - 3.0)
                END,
                success_count = success_count + CASE WHEN ?1 THEN 1 ELSE 0 END,
                total_count = total_count + 1,
                fail_streak = CASE WHEN ?1 THEN 0 ELSE fail_streak + 1 END,
                fail_count = CASE
                    WHEN ?1 THEN CASE WHEN fail_count > 0 THEN fail_count - 1 ELSE 0 END
                    ELSE fail_count + 1
                END,
                last_checked = ?3
            WHERE proxy = ?4
            ",
            params![http_ok, https_ok, checked_at, proxy],
        )?;
        Ok(())
    }

    pub fn update_check_results_batch(
        &self,
        checked_at: &str,
        items: &[(String, bool, bool)],
    ) -> Result<usize> {
        if items.is_empty() {
            return Ok(0);
        }
        let mut conn = self.conn.lock().expect("db mutex poisoned");
        let tx = conn.transaction()?;
        let mut stmt = tx.prepare(
            "
            UPDATE proxies
            SET
                https = CASE WHEN ?1 THEN ?2 ELSE https END,
                score = CASE
                    WHEN ?1 THEN MIN(100.0, score + 1.0)
                    ELSE MAX(1.0, score - 3.0)
                END,
                success_count = success_count + CASE WHEN ?1 THEN 1 ELSE 0 END,
                total_count = total_count + 1,
                fail_streak = CASE WHEN ?1 THEN 0 ELSE fail_streak + 1 END,
                fail_count = CASE
                    WHEN ?1 THEN CASE WHEN fail_count > 0 THEN fail_count - 1 ELSE 0 END
                    ELSE fail_count + 1
                END,
                last_checked = ?3
            WHERE proxy = ?4
            ",
        )?;
        for (proxy, http_ok, https_ok) in items {
            stmt.execute(params![http_ok, https_ok, checked_at, proxy])?;
        }
        drop(stmt);
        tx.commit()?;
        Ok(items.len())
    }

    pub fn delete_failed(&self, max_fail_count: i64) -> Result<usize> {
        let conn = self.conn.lock().expect("db mutex poisoned");
        let changed = conn.execute(
            "DELETE FROM proxies WHERE fail_count > ?1",
            params![max_fail_count],
        )?;
        Ok(changed)
    }

    pub fn get_random_proxy(&self, require_https: bool) -> Result<Option<ProxyRecord>> {
        let conn = self.conn.lock().expect("db mutex poisoned");
        let total: i64 = if require_https {
            conn.query_row("SELECT COUNT(*) FROM proxies WHERE https = 1", [], |row| {
                row.get(0)
            })?
        } else {
            conn.query_row("SELECT COUNT(*) FROM proxies", [], |row| row.get(0))?
        };

        if total <= 0 {
            return Ok(None);
        }

        let offset = rand::rng().random_range(0..total);
        let sql = if require_https {
            "SELECT proxy, https, source, source_tier, score, fail_count, last_checked FROM proxies WHERE https = 1 ORDER BY proxy LIMIT 1 OFFSET ?1"
        } else {
            "SELECT proxy, https, source, source_tier, score, fail_count, last_checked FROM proxies ORDER BY proxy LIMIT 1 OFFSET ?1"
        };

        let item = conn
            .query_row(sql, params![offset], |row| {
                Ok(ProxyRecord {
                    proxy: row.get(0)?,
                    https: row.get::<_, i64>(1)? == 1,
                    source: row.get(2)?,
                    source_tier: row.get(3)?,
                    score: round_to(row.get(4)?, 2),
                    fail_count: row.get(5)?,
                    last_time: row.get(6)?,
                })
            })
            .optional()?;
        Ok(item)
    }

    pub fn get_all(&self, require_https: bool) -> Result<Vec<ProxyRecord>> {
        let conn = self.conn.lock().expect("db mutex poisoned");
        let sql = if require_https {
            "SELECT proxy, https, source, source_tier, score, fail_count, last_checked FROM proxies WHERE https = 1 ORDER BY proxy"
        } else {
            "SELECT proxy, https, source, source_tier, score, fail_count, last_checked FROM proxies ORDER BY proxy"
        };
        let mut stmt = conn.prepare(sql)?;
        let rows = stmt.query_map([], |row| {
            Ok(ProxyRecord {
                proxy: row.get(0)?,
                https: row.get::<_, i64>(1)? == 1,
                source: row.get(2)?,
                source_tier: row.get(3)?,
                score: round_to(row.get(4)?, 2),
                fail_count: row.get(5)?,
                last_time: row.get(6)?,
            })
        })?;

        let mut result = Vec::new();
        for row in rows {
            result.push(row?);
        }
        Ok(result)
    }

    pub fn delete_proxy(&self, proxy: &str) -> Result<bool> {
        let conn = self.conn.lock().expect("db mutex poisoned");
        let changed = conn.execute("DELETE FROM proxies WHERE proxy = ?1", params![proxy])?;
        Ok(changed > 0)
    }

    pub fn delete_all_proxies(&self) -> Result<usize> {
        let conn = self.conn.lock().expect("db mutex poisoned");
        let changed = conn.execute("DELETE FROM proxies", [])?;
        Ok(changed)
    }

    pub fn count(&self) -> Result<CountInfo> {
        let conn = self.conn.lock().expect("db mutex poisoned");
        let total: i64 = conn.query_row("SELECT COUNT(*) FROM proxies", [], |row| row.get(0))?;
        let https: i64 =
            conn.query_row("SELECT COUNT(*) FROM proxies WHERE https = 1", [], |row| {
                row.get(0)
            })?;
        Ok(CountInfo { total, https })
    }

    pub fn list_for_check(&self) -> Result<Vec<String>> {
        let conn = self.conn.lock().expect("db mutex poisoned");
        let mut stmt = conn.prepare("SELECT proxy FROM proxies")?;
        let rows = stmt.query_map([], |row| row.get::<_, String>(0))?;

        let mut items = Vec::new();
        for row in rows {
            items.push(row?);
        }
        Ok(items)
    }

    pub fn list_validation_targets(&self) -> Result<Vec<String>> {
        let conn = self.conn.lock().expect("db mutex poisoned");
        let mut stmt = conn.prepare("SELECT url FROM validation_targets ORDER BY id ASC")?;
        let rows = stmt.query_map([], |row| row.get::<_, String>(0))?;

        let mut items = Vec::new();
        for row in rows {
            items.push(row?);
        }
        Ok(items)
    }

    pub fn replace_validation_targets(&self, targets: &[String]) -> Result<usize> {
        let mut conn = self.conn.lock().expect("db mutex poisoned");
        let tx = conn.transaction()?;
        tx.execute("DELETE FROM validation_targets", [])?;
        let mut stmt = tx.prepare("INSERT INTO validation_targets (url) VALUES (?1)")?;
        let mut inserted = 0_usize;
        for target in targets {
            let value = target.trim();
            if value.is_empty() {
                continue;
            }
            stmt.execute(params![value])?;
            inserted += 1;
        }
        drop(stmt);
        tx.commit()?;
        Ok(inserted)
    }

    pub fn list_lease_candidates(
        &self,
        require_https: bool,
        now_ts: i64,
    ) -> Result<Vec<LeaseCandidate>> {
        let conn = self.conn.lock().expect("db mutex poisoned");
        let mut sql = String::from(
            "
            SELECT
                proxy,
                score,
                success_count,
                total_count,
                avg_latency_ms,
                fail_streak
            FROM proxies
            WHERE cooldown_until <= ?1
              AND lease_until <= ?1
            ",
        );
        if require_https {
            sql.push_str(" AND https = 1");
        }

        let mut stmt = conn.prepare(&sql)?;
        let rows = stmt.query_map(params![now_ts], |row| {
            Ok(LeaseCandidate {
                proxy: row.get(0)?,
                score: row.get(1)?,
                success_count: row.get(2)?,
                total_count: row.get(3)?,
                avg_latency_ms: row.get(4)?,
                fail_streak: row.get(5)?,
            })
        })?;

        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    }

    pub fn try_acquire_lease(
        &self,
        proxy: &str,
        client_id: &str,
        lease_ttl_sec: i64,
        now_ts: i64,
    ) -> Result<Option<(String, i64)>> {
        let lease_id = Uuid::new_v4().simple().to_string();
        let lease_until = now_ts + lease_ttl_sec.max(1);
        let conn = self.conn.lock().expect("db mutex poisoned");
        let changed = conn.execute(
            "
            UPDATE proxies
            SET lease_id = ?1, leased_by = ?2, lease_target_host = ?3, lease_until = ?4
            WHERE proxy = ?5
              AND lease_until <= ?6
              AND cooldown_until <= ?6
            ",
            params![lease_id, client_id, "", lease_until, proxy, now_ts],
        )?;
        if changed > 0 {
            Ok(Some((lease_id, lease_until)))
        } else {
            Ok(None)
        }
    }

    pub fn release_lease(&self, lease_id: &str, client_id: &str) -> Result<bool> {
        let conn = self.conn.lock().expect("db mutex poisoned");
        let changed = if client_id.is_empty() {
            conn.execute(
                "
                UPDATE proxies
                SET lease_id = '', leased_by = '', lease_target_host = '', lease_until = 0
                WHERE lease_id = ?1
                ",
                params![lease_id],
            )?
        } else {
            conn.execute(
                "
                UPDATE proxies
                SET lease_id = '', leased_by = '', lease_target_host = '', lease_until = 0
                WHERE lease_id = ?1 AND leased_by = ?2
                ",
                params![lease_id, client_id],
            )?
        };
        Ok(changed > 0)
    }

    pub fn get_lease_proxy(&self, lease_id: &str, client_id: &str) -> Result<Option<String>> {
        let conn = self.conn.lock().expect("db mutex poisoned");
        let sql = if client_id.is_empty() {
            "SELECT proxy FROM proxies WHERE lease_id = ?1"
        } else {
            "SELECT proxy FROM proxies WHERE lease_id = ?1 AND leased_by = ?2"
        };

        let row = if client_id.is_empty() {
            conn.query_row(sql, params![lease_id], |r| r.get(0))
                .optional()?
        } else {
            conn.query_row(sql, params![lease_id, client_id], |r| r.get(0))
                .optional()?
        };
        Ok(row)
    }

    pub fn is_lease_active(&self, lease_id: &str, client_id: &str, now_ts: i64) -> Result<bool> {
        let conn = self.conn.lock().expect("db mutex poisoned");
        let sql = if client_id.is_empty() {
            "SELECT COUNT(*) FROM proxies WHERE lease_id = ?1 AND lease_until > ?2"
        } else {
            "SELECT COUNT(*) FROM proxies WHERE lease_id = ?1 AND leased_by = ?2 AND lease_until > ?3"
        };
        let count: i64 = if client_id.is_empty() {
            conn.query_row(sql, params![lease_id, now_ts], |r| r.get(0))?
        } else {
            conn.query_row(sql, params![lease_id, client_id, now_ts], |r| r.get(0))?
        };
        Ok(count > 0)
    }

    pub fn get_affinity_proxy(
        &self,
        client_id: &str,
        target_host: &str,
        require_https: bool,
        now_ts: i64,
    ) -> Result<Option<String>> {
        let conn = self.conn.lock().expect("db mutex poisoned");
        let mut sql = String::from(
            "
            SELECT p.proxy
            FROM affinity a
            JOIN proxies p ON p.proxy = a.proxy
            WHERE a.client_id = ?1
              AND a.target_host = ?2
              AND p.lease_until <= ?3
              AND p.cooldown_until <= ?3
            ",
        );
        if require_https {
            sql.push_str(" AND p.https = 1");
        }

        let row = conn
            .query_row(&sql, params![client_id, target_host, now_ts], |r| {
                r.get::<_, String>(0)
            })
            .optional()?;
        Ok(row)
    }

    pub fn record_affinity_success(
        &self,
        client_id: &str,
        target_host: &str,
        proxy: &str,
        now_ts: i64,
    ) -> Result<()> {
        let conn = self.conn.lock().expect("db mutex poisoned");
        conn.execute(
            "
            INSERT INTO affinity (client_id, target_host, proxy, last_success_at, success_count)
            VALUES (?1, ?2, ?3, ?4, 1)
            ON CONFLICT(client_id, target_host) DO UPDATE SET
                proxy = excluded.proxy,
                last_success_at = excluded.last_success_at,
                success_count = affinity.success_count + 1
            ",
            params![client_id, target_host, proxy, now_ts],
        )?;
        Ok(())
    }

    pub fn clear_affinity(&self, client_id: &str, target_host: &str) -> Result<()> {
        let conn = self.conn.lock().expect("db mutex poisoned");
        conn.execute(
            "DELETE FROM affinity WHERE client_id = ?1 AND target_host = ?2",
            params![client_id, target_host],
        )?;
        Ok(())
    }

    fn hash_api_key(raw_key: &str) -> String {
        let mut hasher = Sha256::new();
        hasher.update(raw_key.as_bytes());
        format!("{:x}", hasher.finalize())
    }

    pub fn has_any_api_key(&self) -> Result<bool> {
        let conn = self.conn.lock().expect("db mutex poisoned");
        let total: i64 =
            conn.query_row("SELECT COUNT(*) FROM api_keys WHERE enabled = 1", [], |r| {
                r.get(0)
            })?;
        Ok(total > 0)
    }

    pub fn create_api_key(
        &self,
        key_id: &str,
        raw_key: &str,
        name: &str,
        created_at: i64,
        rate_limit_per_minute: i64,
        bound_client_id: &str,
    ) -> Result<()> {
        let key_hash = Self::hash_api_key(raw_key);
        let key_prefix = raw_key.chars().take(8).collect::<String>();
        let conn = self.conn.lock().expect("db mutex poisoned");
        conn.execute(
            "
            INSERT INTO api_keys (
                id, name, key_hash, key_prefix, enabled, created_at, rate_limit_per_minute, bound_client_id
            )
            VALUES (?1, ?2, ?3, ?4, 1, ?5, ?6, ?7)
            ",
            params![
                key_id,
                name,
                key_hash,
                key_prefix,
                created_at,
                rate_limit_per_minute.max(0),
                bound_client_id
            ],
        )?;
        Ok(())
    }

    pub fn ensure_bootstrap_api_key(
        &self,
        raw_key: &str,
        rate_limit_per_minute: i64,
    ) -> Result<()> {
        if raw_key.trim().is_empty() {
            return Ok(());
        }
        let key_hash = Self::hash_api_key(raw_key);
        let conn = self.conn.lock().expect("db mutex poisoned");
        let existed: Option<String> = conn
            .query_row(
                "SELECT id FROM api_keys WHERE key_hash = ?1",
                params![key_hash],
                |r| r.get(0),
            )
            .optional()?;
        if existed.is_some() {
            return Ok(());
        }

        let key_prefix = raw_key.chars().take(8).collect::<String>();
        conn.execute(
            "
            INSERT INTO api_keys (
                id, name, key_hash, key_prefix, enabled, created_at, rate_limit_per_minute, bound_client_id
            )
            VALUES ('bootstrap', 'bootstrap', ?1, ?2, 1, strftime('%s','now'), ?3, '')
            ",
            params![key_hash, key_prefix, rate_limit_per_minute.max(0)],
        )?;
        Ok(())
    }

    pub fn get_api_key(&self, raw_key: &str) -> Result<Option<ApiKeyInfo>> {
        if raw_key.trim().is_empty() {
            return Ok(None);
        }
        let key_hash = Self::hash_api_key(raw_key);
        let conn = self.conn.lock().expect("db mutex poisoned");
        let info = conn
            .query_row(
                "
                SELECT id, name, key_prefix, enabled, created_at, rate_limit_per_minute, bound_client_id
                FROM api_keys
                WHERE key_hash = ?1
                ",
                params![key_hash],
                |r| {
                    Ok(ApiKeyInfo {
                        id: r.get(0)?,
                        name: r.get(1)?,
                        key_prefix: r.get(2)?,
                        enabled: r.get::<_, i64>(3)? == 1,
                        created_at: r.get(4)?,
                        rate_limit_per_minute: r.get(5)?,
                        bound_client_id: r.get(6)?,
                    })
                },
            )
            .optional()?;

        Ok(info.filter(|v| v.enabled))
    }

    pub fn list_api_keys(&self) -> Result<Vec<ApiKeyInfo>> {
        let conn = self.conn.lock().expect("db mutex poisoned");
        let mut stmt = conn.prepare(
            "
            SELECT id, name, key_prefix, enabled, created_at, rate_limit_per_minute, bound_client_id
            FROM api_keys
            ORDER BY created_at DESC
            ",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok(ApiKeyInfo {
                id: r.get(0)?,
                name: r.get(1)?,
                key_prefix: r.get(2)?,
                enabled: r.get::<_, i64>(3)? == 1,
                created_at: r.get(4)?,
                rate_limit_per_minute: r.get(5)?,
                bound_client_id: r.get(6)?,
            })
        })?;

        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    }

    pub fn revoke_api_key(&self, key_id: &str) -> Result<bool> {
        let conn = self.conn.lock().expect("db mutex poisoned");
        let changed = conn.execute(
            "UPDATE api_keys SET enabled = 0 WHERE id = ?1",
            params![key_id],
        )?;
        Ok(changed > 0)
    }

    pub fn is_target_cooling(&self, target_host: &str, now_ts: i64) -> Result<bool> {
        if target_host.trim().is_empty() {
            return Ok(false);
        }
        let conn = self.conn.lock().expect("db mutex poisoned");
        let row = conn
            .query_row(
                "SELECT cooldown_until FROM target_cooldown WHERE target_host = ?1",
                params![target_host],
                |r| r.get::<_, i64>(0),
            )
            .optional()?;
        Ok(row.map(|v| v > now_ts).unwrap_or(false))
    }

    pub fn set_target_cooldown(
        &self,
        target_host: &str,
        cooldown_seconds: i64,
        now_ts: i64,
    ) -> Result<()> {
        if target_host.trim().is_empty() || cooldown_seconds <= 0 {
            return Ok(());
        }
        let cooldown_until = now_ts + cooldown_seconds;
        let conn = self.conn.lock().expect("db mutex poisoned");
        conn.execute(
            "
            INSERT INTO target_cooldown (target_host, cooldown_until)
            VALUES (?1, ?2)
            ON CONFLICT(target_host) DO UPDATE SET
                cooldown_until = CASE
                    WHEN excluded.cooldown_until > target_cooldown.cooldown_until THEN excluded.cooldown_until
                    ELSE target_cooldown.cooldown_until
                END
            ",
            params![target_host, cooldown_until],
        )?;
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub fn apply_report(
        &self,
        proxy: &str,
        target_host: &str,
        result: &str,
        success: bool,
        latency_ms: i64,
        cooldown_seconds: i64,
        fail_count_delta: i64,
        now_ts: i64,
    ) -> Result<()> {
        let conn = self.conn.lock().expect("db mutex poisoned");
        let current = conn
            .query_row(
                "
                SELECT score, success_count, total_count, avg_latency_ms, fail_streak, fail_count
                FROM proxies
                WHERE proxy = ?1
                ",
                params![proxy],
                |r| {
                    Ok((
                        r.get::<_, f64>(0)?,
                        r.get::<_, i64>(1)?,
                        r.get::<_, i64>(2)?,
                        r.get::<_, f64>(3)?,
                        r.get::<_, i64>(4)?,
                        r.get::<_, i64>(5)?,
                    ))
                },
            )
            .optional()?;

        let Some((
            score0,
            success_count0,
            total_count0,
            old_avg_latency,
            fail_streak0,
            fail_count0,
        )) = current
        else {
            return Ok(());
        };

        let total_count = total_count0 + 1;
        let success_count = success_count0 + if success { 1 } else { 0 };
        let fail_streak = if success { 0 } else { fail_streak0 + 1 };
        let latency = latency_ms.max(0);
        let avg_latency = if total_count == 1 {
            latency as f64
        } else {
            ((old_avg_latency * ((total_count - 1) as f64)) + latency as f64) / (total_count as f64)
        };
        let score = (score0 + if success { 3.0 } else { -8.0 }).clamp(1.0, 100.0);
        let fail_count = (fail_count0 + fail_count_delta).max(0);
        let cooldown_until = now_ts + cooldown_seconds.max(0);

        conn.execute(
            "
            UPDATE proxies
            SET
                score = ?1,
                success_count = ?2,
                total_count = ?3,
                avg_latency_ms = ?4,
                fail_streak = ?5,
                cooldown_until = ?6,
                fail_count = ?7,
                lease_id = '',
                leased_by = '',
                lease_target_host = '',
                lease_until = 0
            WHERE proxy = ?8
            ",
            params![
                score,
                success_count,
                total_count,
                avg_latency,
                fail_streak,
                cooldown_until,
                fail_count,
                proxy
            ],
        )?;

        conn.execute(
            "INSERT INTO report_events (target_host, result, created_at) VALUES (?1, ?2, ?3)",
            params![target_host, result, now_ts],
        )?;
        Ok(())
    }

    pub fn lease_stats(&self, now_ts: i64) -> Result<LeaseStats> {
        let window_start = now_ts - 300;
        let conn = self.conn.lock().expect("db mutex poisoned");

        let total: i64 = conn.query_row("SELECT COUNT(*) FROM proxies", [], |r| r.get(0))?;
        let available: i64 = conn.query_row(
            "SELECT COUNT(*) FROM proxies WHERE lease_until <= ?1 AND cooldown_until <= ?1",
            params![now_ts],
            |r| r.get(0),
        )?;
        let cooling: i64 = conn.query_row(
            "SELECT COUNT(*) FROM proxies WHERE cooldown_until > ?1",
            params![now_ts],
            |r| r.get(0),
        )?;
        let leased: i64 = conn.query_row(
            "SELECT COUNT(*) FROM proxies WHERE lease_until > ?1",
            params![now_ts],
            |r| r.get(0),
        )?;
        let avg_score_raw: Option<f64> = conn
            .query_row("SELECT AVG(score) FROM proxies", [], |r| r.get(0))
            .optional()?
            .flatten();
        let total_events_5m: i64 = conn.query_row(
            "SELECT COUNT(*) FROM report_events WHERE created_at >= ?1",
            params![window_start],
            |r| r.get(0),
        )?;
        let success_events_5m: i64 = conn.query_row(
            "SELECT COUNT(*) FROM report_events WHERE created_at >= ?1 AND result = 'success'",
            params![window_start],
            |r| r.get(0),
        )?;
        let ban_events_5m: i64 = conn.query_row(
            "SELECT COUNT(*) FROM report_events WHERE created_at >= ?1 AND result IN ('ban', 'forbidden')",
            params![window_start],
            |r| r.get(0),
        )?;
        let cooling_targets: i64 = conn.query_row(
            "SELECT COUNT(*) FROM target_cooldown WHERE cooldown_until > ?1",
            params![now_ts],
            |r| r.get(0),
        )?;

        let success_rate = if total_events_5m > 0 {
            (success_events_5m as f64) / (total_events_5m as f64)
        } else {
            0.0
        };
        let ban_rate = if total_events_5m > 0 {
            (ban_events_5m as f64) / (total_events_5m as f64)
        } else {
            0.0
        };

        Ok(LeaseStats {
            total,
            available,
            cooling,
            leased,
            avg_score: round_to(avg_score_raw.unwrap_or(0.0), 2),
            events_5m: total_events_5m,
            success_rate_5m: round_to(success_rate, 4),
            ban_rate_5m: round_to(ban_rate, 4),
            cooling_targets,
        })
    }

    pub fn admin_dashboard(&self, now_ts: i64) -> Result<AdminDashboard> {
        let window_start = now_ts - 300;
        let conn = self.conn.lock().expect("db mutex poisoned");

        let row = conn.query_row(
            "
            SELECT
                COUNT(*) AS total,
                SUM(CASE WHEN https = 1 THEN 1 ELSE 0 END) AS https_count,
                SUM(CASE WHEN source_tier = 'paid' THEN 1 ELSE 0 END) AS paid_count,
                SUM(CASE WHEN source_tier != 'paid' THEN 1 ELSE 0 END) AS free_count,
                SUM(CASE WHEN lease_until > ?1 THEN 1 ELSE 0 END) AS leased_count,
                SUM(CASE WHEN cooldown_until > ?1 THEN 1 ELSE 0 END) AS cooling_count,
                AVG(avg_latency_ms) AS avg_latency_ms
            FROM proxies
            ",
            params![now_ts],
            |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, Option<i64>>(1)?.unwrap_or(0),
                    r.get::<_, Option<i64>>(2)?.unwrap_or(0),
                    r.get::<_, Option<i64>>(3)?.unwrap_or(0),
                    r.get::<_, Option<i64>>(4)?.unwrap_or(0),
                    r.get::<_, Option<i64>>(5)?.unwrap_or(0),
                    r.get::<_, Option<f64>>(6)?.unwrap_or(0.0),
                ))
            },
        )?;

        let (
            total,
            https_count,
            paid_count,
            free_count,
            leased_count,
            cooling_count,
            avg_latency_ms,
        ) = row;

        let keys = conn.query_row(
            "
            SELECT
                COUNT(*) AS total_keys,
                SUM(CASE WHEN enabled = 1 THEN 1 ELSE 0 END) AS enabled_keys
            FROM api_keys
            ",
            [],
            |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, Option<i64>>(1)?.unwrap_or(0),
                ))
            },
        )?;
        let (total_keys, enabled_keys) = keys;

        let mut risky_stmt = conn.prepare(
            "
            SELECT
                proxy,
                source_tier,
                fail_count,
                fail_streak,
                score,
                avg_latency_ms,
                leased_by,
                last_checked
            FROM proxies
            ORDER BY fail_count DESC, fail_streak DESC, score ASC
            LIMIT 30
            ",
        )?;
        let risky_rows = risky_stmt.query_map([], |r| {
            Ok(RiskyProxy {
                proxy: r.get(0)?,
                source_tier: r.get(1)?,
                fail_count: r.get(2)?,
                fail_streak: r.get(3)?,
                score: round_to(r.get(4)?, 2),
                avg_latency_ms: round_to(r.get(5)?, 2),
                leased_by: r.get(6)?,
                last_checked: r.get(7)?,
            })
        })?;

        let mut risky_proxies = Vec::new();
        for row in risky_rows {
            risky_proxies.push(row?);
        }

        let mut event_stmt = conn.prepare(
            "
            SELECT result, COUNT(*) AS c
            FROM report_events
            WHERE created_at >= ?1
            GROUP BY result
            ORDER BY c DESC
            ",
        )?;
        let event_rows = event_stmt.query_map(params![window_start], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?))
        })?;
        let mut events_5m = HashMap::new();
        for row in event_rows {
            let (result, c) = row?;
            events_5m.insert(result, c);
        }

        Ok(AdminDashboard {
            total,
            https_count,
            paid_count,
            free_count,
            leased_count,
            cooling_count,
            avg_latency_ms: round_to(avg_latency_ms, 2),
            total_keys,
            enabled_keys,
            disabled_keys: (total_keys - enabled_keys).max(0),
            events_5m,
            risky_proxies,
        })
    }

    pub fn list_report_events(&self, limit: i64) -> Result<Vec<ReportEventLog>> {
        let conn = self.conn.lock().expect("db mutex poisoned");
        let mut result = Vec::new();
        if limit <= 0 {
            let mut stmt = conn.prepare(
                "
                SELECT id, target_host, result, created_at
                FROM report_events
                ORDER BY created_at DESC, id DESC
                ",
            )?;
            let rows = stmt.query_map([], |r| {
                Ok(ReportEventLog {
                    id: r.get(0)?,
                    target_host: r.get(1)?,
                    result: r.get(2)?,
                    created_at: r.get(3)?,
                })
            })?;
            for row in rows {
                result.push(row?);
            }
        } else {
            let capped = limit.clamp(1, 5000);
            let mut stmt = conn.prepare(
                "
                SELECT id, target_host, result, created_at
                FROM report_events
                ORDER BY created_at DESC, id DESC
                LIMIT ?1
                ",
            )?;
            let rows = stmt.query_map(params![capped], |r| {
                Ok(ReportEventLog {
                    id: r.get(0)?,
                    target_host: r.get(1)?,
                    result: r.get(2)?,
                    created_at: r.get(3)?,
                })
            })?;
            for row in rows {
                result.push(row?);
            }
        }
        Ok(result)
    }

    pub fn append_log(&self, category: &str, message: &str, created_at: i64) -> Result<()> {
        let conn = self.conn.lock().expect("db mutex poisoned");
        conn.execute(
            "INSERT INTO app_logs (category, message, created_at) VALUES (?1, ?2, ?3)",
            params![category, message, created_at],
        )?;
        Ok(())
    }

    pub fn append_logs_batch(&self, entries: &[(String, String, i64)]) -> Result<usize> {
        if entries.is_empty() {
            return Ok(0);
        }
        let mut conn = self.conn.lock().expect("db mutex poisoned");
        let tx = conn.transaction()?;
        let mut stmt = tx.prepare(
            "INSERT INTO app_logs (category, message, created_at) VALUES (?1, ?2, ?3)",
        )?;
        for (category, message, created_at) in entries {
            stmt.execute(params![category, message, created_at])?;
        }
        drop(stmt);
        tx.commit()?;
        Ok(entries.len())
    }

    pub fn list_app_logs(&self, limit: i64) -> Result<Vec<AppLogEntry>> {
        let conn = self.conn.lock().expect("db mutex poisoned");
        let mut result = Vec::new();
        if limit <= 0 {
            let mut stmt = conn.prepare(
                "
                SELECT id, category, message, created_at
                FROM app_logs
                ORDER BY created_at DESC, id DESC
                ",
            )?;
            let rows = stmt.query_map([], |r| {
                Ok(AppLogEntry {
                    id: r.get(0)?,
                    category: r.get(1)?,
                    message: r.get(2)?,
                    created_at: r.get(3)?,
                })
            })?;
            for row in rows {
                result.push(row?);
            }
        } else {
            let capped = limit.clamp(1, 10000);
            let mut stmt = conn.prepare(
                "
                SELECT id, category, message, created_at
                FROM app_logs
                ORDER BY created_at DESC, id DESC
                LIMIT ?1
                ",
            )?;
            let rows = stmt.query_map(params![capped], |r| {
                Ok(AppLogEntry {
                    id: r.get(0)?,
                    category: r.get(1)?,
                    message: r.get(2)?,
                    created_at: r.get(3)?,
                })
            })?;
            for row in rows {
                result.push(row?);
            }
        }
        Ok(result)
    }
}

fn round_to(v: f64, precision: i32) -> f64 {
    let factor = 10_f64.powi(precision);
    (v * factor).round() / factor
}

#[cfg(test)]
mod tests {
    use super::SQLiteStore;

    fn query_proxy_metrics(
        store: &SQLiteStore,
        proxy: &str,
    ) -> (f64, i64, i64, f64, i64, i64, i64) {
        let conn = store.conn.lock().expect("db mutex poisoned");
        conn.query_row(
            "
            SELECT score, success_count, total_count, avg_latency_ms, fail_streak, fail_count, cooldown_until
            FROM proxies
            WHERE proxy = ?1
            ",
            rusqlite::params![proxy],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?)),
        )
        .expect("proxy row should exist")
    }

    #[test]
    fn apply_report_updates_score_and_counters() {
        let store = SQLiteStore::new(":memory:").expect("create store");
        store
            .upsert_proxy("1.1.1.1:80", "test_source", "free")
            .expect("upsert proxy");

        store
            .apply_report(
                "1.1.1.1:80",
                "example.com",
                "success",
                true,
                100,
                0,
                -1,
                1000,
            )
            .expect("apply report");

        let (
            score,
            success_count,
            total_count,
            avg_latency,
            fail_streak,
            fail_count,
            cooldown_until,
        ) = query_proxy_metrics(&store, "1.1.1.1:80");

        assert_eq!(score, 53.0);
        assert_eq!(success_count, 1);
        assert_eq!(total_count, 1);
        assert_eq!(avg_latency, 100.0);
        assert_eq!(fail_streak, 0);
        assert_eq!(fail_count, 0);
        assert_eq!(cooldown_until, 1000);
    }

    #[test]
    fn cooldown_is_monotonic_and_failure_penalty_applies() {
        let store = SQLiteStore::new(":memory:").expect("create store");
        store
            .upsert_proxy("2.2.2.2:8080", "test_source", "free")
            .expect("upsert proxy");

        store
            .set_target_cooldown("target-a", 60, 100)
            .expect("set cooldown 1");
        store
            .set_target_cooldown("target-a", 10, 120)
            .expect("set cooldown 2");

        assert!(store
            .is_target_cooling("target-a", 150)
            .expect("cooling check"));
        assert!(!store
            .is_target_cooling("target-a", 161)
            .expect("cooling check"));

        store
            .apply_report("2.2.2.2:8080", "target-a", "ban", false, 200, 1800, 2, 1000)
            .expect("apply ban report");

        let (
            score,
            success_count,
            total_count,
            avg_latency,
            fail_streak,
            fail_count,
            cooldown_until,
        ) = query_proxy_metrics(&store, "2.2.2.2:8080");

        assert_eq!(score, 42.0);
        assert_eq!(success_count, 0);
        assert_eq!(total_count, 1);
        assert_eq!(avg_latency, 200.0);
        assert_eq!(fail_streak, 1);
        assert_eq!(fail_count, 2);
        assert_eq!(cooldown_until, 2800);
    }

    #[test]
    fn check_updates_score_and_health_counters() {
        let store = SQLiteStore::new(":memory:").expect("create store");
        store
            .upsert_proxy("3.3.3.3:3128", "test_source", "free")
            .expect("upsert proxy");

        store
            .update_check_results_batch(
                "2026-02-09 12:00:00",
                &[("3.3.3.3:3128".to_string(), false, false)],
            )
            .expect("failed check update");

        let (score1, success_count1, total_count1, _, fail_streak1, fail_count1, _) =
            query_proxy_metrics(&store, "3.3.3.3:3128");
        assert_eq!(score1, 47.0);
        assert_eq!(success_count1, 0);
        assert_eq!(total_count1, 1);
        assert_eq!(fail_streak1, 1);
        assert_eq!(fail_count1, 1);

        store
            .update_check_results_batch(
                "2026-02-09 12:00:01",
                &[("3.3.3.3:3128".to_string(), true, true)],
            )
            .expect("successful check update");

        let (score2, success_count2, total_count2, _, fail_streak2, fail_count2, _) =
            query_proxy_metrics(&store, "3.3.3.3:3128");
        assert_eq!(score2, 48.0);
        assert_eq!(success_count2, 1);
        assert_eq!(total_count2, 2);
        assert_eq!(fail_streak2, 0);
        assert_eq!(fail_count2, 0);
    }
}
