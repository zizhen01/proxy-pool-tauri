use std::collections::HashMap;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProxyRecord {
    pub proxy: String,
    pub https: bool,
    pub source: String,
    pub source_tier: String,
    pub score: f64,
    pub fail_count: i64,
    pub last_time: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct CountInfo {
    pub total: i64,
    pub https: i64,
}

#[derive(Debug, Clone)]
pub struct LeaseCandidate {
    pub proxy: String,
    pub score: f64,
    pub success_count: i64,
    pub total_count: i64,
    pub avg_latency_ms: f64,
    pub fail_streak: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct LeaseInfo {
    pub lease_id: String,
    pub proxy: String,
    pub lease_until: i64,
    pub client_id: String,
    pub target_host: String,
    pub require_https: bool,
    pub sticky_hit: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct LeaseAndTestResult {
    pub lease: Option<LeaseInfo>,
    pub tested_url: String,
    pub result: String,
    pub success: bool,
    pub latency_ms: i64,
    pub status_code: Option<u16>,
    pub error: Option<String>,
    pub reported: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct LeaseGatewayInfo {
    pub lease: LeaseInfo,
    pub local_host: String,
    pub local_port: u16,
    pub proxy_url: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct ActiveGatewayInfo {
    pub lease_id: String,
    pub client_id: String,
    pub target_host: String,
    pub lease_until: i64,
    pub local_host: String,
    pub local_port: u16,
    pub proxy_url: String,
    pub upstream_proxy: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct LeaseStats {
    pub total: i64,
    pub available: i64,
    pub cooling: i64,
    pub leased: i64,
    pub avg_score: f64,
    pub events_5m: i64,
    pub success_rate_5m: f64,
    pub ban_rate_5m: f64,
    pub cooling_targets: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct ApiKeyInfo {
    pub id: String,
    pub name: String,
    pub key_prefix: String,
    pub enabled: bool,
    pub created_at: i64,
    pub rate_limit_per_minute: i64,
    pub bound_client_id: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct CreatedApiKey {
    pub id: String,
    pub name: String,
    pub api_key: String,
    pub rate_limit_per_minute: i64,
    pub bound_client_id: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct RiskyProxy {
    pub proxy: String,
    pub source_tier: String,
    pub fail_count: i64,
    pub fail_streak: i64,
    pub score: f64,
    pub avg_latency_ms: f64,
    pub leased_by: String,
    pub last_checked: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct AdminDashboard {
    pub total: i64,
    pub https_count: i64,
    pub paid_count: i64,
    pub free_count: i64,
    pub leased_count: i64,
    pub cooling_count: i64,
    pub avg_latency_ms: f64,
    pub total_keys: i64,
    pub enabled_keys: i64,
    pub disabled_keys: i64,
    pub events_5m: HashMap<String, i64>,
    pub risky_proxies: Vec<RiskyProxy>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ReportEventLog {
    pub id: i64,
    pub target_host: String,
    pub result: String,
    pub created_at: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct AppLogEntry {
    pub id: i64,
    pub category: String,
    pub message: String,
    pub created_at: i64,
}
