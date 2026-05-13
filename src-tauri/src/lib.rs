mod fetch_engine;
mod models;
mod service;
mod settings;
mod store;

use std::sync::Arc;

use service::ProxyService;
use settings::Settings;
use tauri::{Emitter, Manager, State};

struct AppState {
    service: Arc<ProxyService>,
}

fn to_err<T: std::fmt::Display>(e: T) -> String {
    e.to_string()
}

async fn run_blocking<T, F>(task: F) -> Result<T, String>
where
    T: Send + 'static,
    F: FnOnce() -> Result<T, String> + Send + 'static,
{
    tauri::async_runtime::spawn_blocking(task)
        .await
        .map_err(to_err)?
}

#[tauri::command]
async fn fetch_once(state: State<'_, AppState>) -> Result<usize, String> {
    let service = Arc::clone(&state.service);
    run_blocking(move || service.fetch_once().map_err(to_err)).await
}

#[tauri::command]
async fn check_once(state: State<'_, AppState>) -> Result<usize, String> {
    let service = Arc::clone(&state.service);
    run_blocking(move || service.check_once().map_err(to_err)).await
}

#[tauri::command]
async fn get_proxy(
    state: State<'_, AppState>,
    require_https: Option<bool>,
) -> Result<Option<models::ProxyRecord>, String> {
    let service = Arc::clone(&state.service);
    run_blocking(move || {
        service
            .get_proxy(require_https.unwrap_or(false))
            .map_err(to_err)
    })
    .await
}

#[tauri::command]
async fn pop_proxy(
    state: State<'_, AppState>,
    require_https: Option<bool>,
) -> Result<Option<models::ProxyRecord>, String> {
    let service = Arc::clone(&state.service);
    run_blocking(move || {
        service
            .pop_proxy(require_https.unwrap_or(false))
            .map_err(to_err)
    })
    .await
}

#[tauri::command]
async fn get_all(
    state: State<'_, AppState>,
    require_https: Option<bool>,
) -> Result<Vec<models::ProxyRecord>, String> {
    let service = Arc::clone(&state.service);
    run_blocking(move || {
        service
            .get_all(require_https.unwrap_or(false))
            .map_err(to_err)
    })
    .await
}

#[tauri::command]
async fn delete_proxy(state: State<'_, AppState>, proxy: String) -> Result<bool, String> {
    let service = Arc::clone(&state.service);
    run_blocking(move || service.delete_proxy(&proxy).map_err(to_err)).await
}

#[tauri::command]
async fn delete_all_proxies(state: State<'_, AppState>) -> Result<usize, String> {
    let service = Arc::clone(&state.service);
    run_blocking(move || service.delete_all_proxies().map_err(to_err)).await
}

#[tauri::command]
async fn count(state: State<'_, AppState>) -> Result<models::CountInfo, String> {
    let service = Arc::clone(&state.service);
    run_blocking(move || service.count().map_err(to_err)).await
}

#[tauri::command]
async fn lease_proxy(
    state: State<'_, AppState>,
    client_id: String,
    target_host: String,
    require_https: Option<bool>,
    lease_ttl_sec: Option<i64>,
) -> Result<Option<models::LeaseInfo>, String> {
    let service = Arc::clone(&state.service);
    run_blocking(move || {
        service
            .lease_proxy(
                &client_id,
                &target_host,
                require_https.unwrap_or(false),
                lease_ttl_sec.unwrap_or(60),
            )
            .map_err(to_err)
    })
    .await
}

#[tauri::command]
async fn create_lease_gateway(
    state: State<'_, AppState>,
    client_id: String,
    target_host: String,
    require_https: Option<bool>,
    lease_ttl_sec: Option<i64>,
    preferred_port: Option<u16>,
) -> Result<Option<models::LeaseGatewayInfo>, String> {
    let service = Arc::clone(&state.service);
    run_blocking(move || {
        service
            .create_lease_gateway(
                &client_id,
                &target_host,
                require_https.unwrap_or(false),
                lease_ttl_sec.unwrap_or(60),
                preferred_port,
            )
            .map_err(to_err)
    })
    .await
}

#[tauri::command]
async fn list_active_gateways(
    state: State<'_, AppState>,
) -> Result<Vec<models::ActiveGatewayInfo>, String> {
    let service = Arc::clone(&state.service);
    run_blocking(move || service.list_active_gateways().map_err(to_err)).await
}

#[tauri::command]
async fn release_lease(
    state: State<'_, AppState>,
    lease_id: String,
    client_id: Option<String>,
) -> Result<bool, String> {
    let service = Arc::clone(&state.service);
    run_blocking(move || {
        service
            .release_lease(&lease_id, client_id.as_deref().unwrap_or(""))
            .map_err(to_err)
    })
    .await
}

#[tauri::command]
async fn report_lease(
    state: State<'_, AppState>,
    lease_id: String,
    client_id: String,
    result: String,
    latency_ms: Option<i64>,
) -> Result<bool, String> {
    let service = Arc::clone(&state.service);
    run_blocking(move || {
        service
            .report_lease(&lease_id, &client_id, &result, latency_ms.unwrap_or(0))
            .map_err(to_err)
    })
    .await
}

#[tauri::command]
async fn lease_and_test(
    state: State<'_, AppState>,
    client_id: String,
    target_host: String,
    require_https: Option<bool>,
    lease_ttl_sec: Option<i64>,
    auto_report: Option<bool>,
) -> Result<Option<models::LeaseAndTestResult>, String> {
    let service = Arc::clone(&state.service);
    run_blocking(move || {
        service
            .lease_and_test(
                &client_id,
                &target_host,
                require_https.unwrap_or(false),
                lease_ttl_sec.unwrap_or(60),
                auto_report.unwrap_or(true),
            )
            .map_err(to_err)
    })
    .await
}

#[tauri::command]
async fn lease_stats(state: State<'_, AppState>) -> Result<models::LeaseStats, String> {
    let service = Arc::clone(&state.service);
    run_blocking(move || service.lease_stats().map_err(to_err)).await
}

#[tauri::command]
async fn is_target_cooling(state: State<'_, AppState>, target_host: String) -> Result<bool, String> {
    let service = Arc::clone(&state.service);
    run_blocking(move || service.is_target_cooling(&target_host).map_err(to_err)).await
}

#[tauri::command]
async fn has_any_api_key(state: State<'_, AppState>) -> Result<bool, String> {
    let service = Arc::clone(&state.service);
    run_blocking(move || service.has_any_api_key().map_err(to_err)).await
}

#[tauri::command]
async fn validate_api_key(
    state: State<'_, AppState>,
    raw_key: String,
    client_id: Option<String>,
) -> Result<Option<models::ApiKeyInfo>, String> {
    let service = Arc::clone(&state.service);
    run_blocking(move || {
        service
            .validate_api_key(&raw_key, client_id.as_deref().unwrap_or(""))
            .map_err(to_err)
    })
    .await
}

#[tauri::command]
async fn create_api_key(
    state: State<'_, AppState>,
    name: String,
    rate_limit_per_minute: i64,
    bound_client_id: Option<String>,
) -> Result<models::CreatedApiKey, String> {
    let service = Arc::clone(&state.service);
    run_blocking(move || {
        service
            .create_api_key(
                &name,
                rate_limit_per_minute,
                bound_client_id.as_deref().unwrap_or(""),
            )
            .map_err(to_err)
    })
    .await
}

#[tauri::command]
async fn list_api_keys(state: State<'_, AppState>) -> Result<Vec<models::ApiKeyInfo>, String> {
    let service = Arc::clone(&state.service);
    run_blocking(move || service.list_api_keys().map_err(to_err)).await
}

#[tauri::command]
async fn revoke_api_key(state: State<'_, AppState>, key_id: String) -> Result<bool, String> {
    let service = Arc::clone(&state.service);
    run_blocking(move || service.revoke_api_key(&key_id).map_err(to_err)).await
}

#[tauri::command]
async fn admin_dashboard(state: State<'_, AppState>) -> Result<models::AdminDashboard, String> {
    let service = Arc::clone(&state.service);
    run_blocking(move || service.admin_dashboard().map_err(to_err)).await
}

#[tauri::command]
async fn list_report_events(
    state: State<'_, AppState>,
    limit: Option<i64>,
) -> Result<Vec<models::ReportEventLog>, String> {
    let service = Arc::clone(&state.service);
    run_blocking(move || service.list_report_events(limit.unwrap_or(0)).map_err(to_err)).await
}

#[tauri::command]
async fn list_app_logs(
    state: State<'_, AppState>,
    limit: Option<i64>,
) -> Result<Vec<models::AppLogEntry>, String> {
    let service = Arc::clone(&state.service);
    run_blocking(move || service.list_app_logs(limit.unwrap_or(0)).map_err(to_err)).await
}

#[tauri::command]
async fn list_validation_targets(state: State<'_, AppState>) -> Result<Vec<String>, String> {
    let service = Arc::clone(&state.service);
    run_blocking(move || service.list_validation_targets().map_err(to_err)).await
}

#[tauri::command]
async fn replace_validation_targets(
    state: State<'_, AppState>,
    targets: Vec<String>,
) -> Result<usize, String> {
    let service = Arc::clone(&state.service);
    run_blocking(move || service.replace_validation_targets(targets).map_err(to_err)).await
}

#[tauri::command]
fn start_scheduler(state: State<'_, AppState>) -> bool {
    state.service.start_scheduler()
}

#[tauri::command]
fn stop_scheduler(state: State<'_, AppState>) -> bool {
    state.service.stop_scheduler()
}

#[tauri::command]
fn start_fetch_scheduler(state: State<'_, AppState>) -> bool {
    state.service.start_fetch_scheduler()
}

#[tauri::command]
fn stop_fetch_scheduler(state: State<'_, AppState>) -> bool {
    state.service.stop_fetch_scheduler()
}

#[tauri::command]
fn start_check_scheduler(state: State<'_, AppState>) -> bool {
    state.service.start_check_scheduler()
}

#[tauri::command]
fn stop_check_scheduler(state: State<'_, AppState>) -> bool {
    state.service.stop_check_scheduler()
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let settings = Settings::from_env();
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .setup(move |app| {
            let app_data = app.path().app_data_dir()?;
            let resource_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));

            let sqlite_path = settings.resolved_sqlite_path(&app_data);
            let sources_path = settings.resolved_sources_path(&resource_dir);

            let service = ProxyService::new(settings.clone(), &sqlite_path, &sources_path)?;
            app.manage(AppState {
                service: Arc::new(service),
            });

            // Listen for window focus changes
            if let Some(window) = app.get_webview_window("main") {
                let w = window.clone();
                window.on_window_event(move |event| {
                    if let tauri::WindowEvent::Focused(focused) = event {
                        w.emit("window-focus-change", focused).unwrap();
                    }
                });
            }

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            fetch_once,
            check_once,
            get_proxy,
            pop_proxy,
            get_all,
            delete_proxy,
            delete_all_proxies,
            count,
            lease_proxy,
            create_lease_gateway,
            list_active_gateways,
            release_lease,
            report_lease,
            lease_and_test,
            lease_stats,
            is_target_cooling,
            has_any_api_key,
            validate_api_key,
            create_api_key,
            list_api_keys,
            revoke_api_key,
            admin_dashboard,
            list_report_events,
            list_app_logs,
            list_validation_targets,
            replace_validation_targets,
            start_scheduler,
            stop_scheduler,
            start_fetch_scheduler,
            stop_fetch_scheduler,
            start_check_scheduler,
            stop_check_scheduler
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
