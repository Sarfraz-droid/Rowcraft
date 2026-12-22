//! The desktop app: a Tauri shell. The window is the web frontend in `../src`; everything it can
//! do is a command below that forwards to `rowcraft-ui-model`, where the logic is unit-tested.
//!
//! Commands that touch the network or the disk are `async` so they never block the UI thread. Tauri
//! runs them on a tokio runtime, which is what the database drivers need.

use std::sync::Arc;

use rowcraft_core::Engine;
use rowcraft_model::Catalog;
use rowcraft_ui_model::{
    AddedSource, Bootstrap, Draft, DriverInfo, FormDefaults, Paths, QueryOutput, SourceSummary,
    Workbench,
};
use tauri::{Manager, State};

mod ai_router;
mod driver_download;

#[tauri::command]
async fn downloaded_drivers() -> Result<driver_download::DownloadInventory, String> {
    tauri::async_runtime::spawn_blocking(|| {
        driver_download::inventory(&rowcraft_config::config_dir())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn remove_downloaded_driver(id: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        driver_download::remove(&id, &rowcraft_config::config_dir())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn open_driver_vendor(id: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || driver_download::open_vendor(&id))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn driver_package(id: String) -> Result<driver_download::PackageStatus, String> {
    tauri::async_runtime::spawn_blocking(move || {
        driver_download::status(&id, &rowcraft_config::config_dir())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn download_driver(
    id: String,
    on_progress: tauri::ipc::Channel<String>,
) -> Result<driver_download::PackageStatus, String> {
    driver_download::install(&id, &rowcraft_config::config_dir(), |message| {
        let _ = on_progress.send(message);
    })
    .await
}

#[tauri::command]
async fn import_jdbc_jar(
    wb: State<'_, Workbench>,
    request: tauri::ipc::Request<'_>,
) -> Result<String, String> {
    let tauri::ipc::InvokeBody::Raw(bytes) = request.body() else {
        return Err("Choose a JDBC driver JAR file to upload.".into());
    };
    let directory = wb.jdbc_import_directory();
    let bytes = bytes.clone();
    tauri::async_runtime::spawn_blocking(move || {
        rowcraft_ui_model::jdbc_file::import(&directory, &bytes)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn import_sqlite(
    wb: State<'_, Workbench>,
    request: tauri::ipc::Request<'_>,
) -> Result<rowcraft_ui_model::sqlite_file::ImportedSqlite, String> {
    let tauri::ipc::InvokeBody::Raw(bytes) = request.body() else {
        return Err("Choose a SQLite file to upload.".into());
    };
    let directory = wb.sqlite_import_directory();
    let bytes = bytes.clone();
    tauri::async_runtime::spawn_blocking(move || {
        rowcraft_ui_model::sqlite_file::import(&directory, &bytes)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn driver_settings(
    wb: State<'_, Workbench>,
) -> Result<rowcraft_ui_model::DriverSettings, String> {
    wb.driver_settings()
}

#[tauri::command]
async fn save_driver(
    wb: State<'_, Workbench>,
    driver: rowcraft_config::CustomDriverConfig,
) -> Result<Vec<DriverInfo>, String> {
    wb.save_driver(driver)
}

#[tauri::command]
async fn remove_driver(wb: State<'_, Workbench>, id: String) -> Result<Vec<DriverInfo>, String> {
    wb.remove_driver(&id)
}

#[tauri::command]
fn bootstrap(wb: State<'_, Workbench>) -> Bootstrap {
    wb.bootstrap()
}

#[tauri::command]
fn source_properties(
    wb: State<'_, Workbench>,
    name: String,
) -> Result<rowcraft_ui_model::source_properties::SourceProperties, String> {
    wb.source_properties(&name)
}

/// The whole driver catalog; the dialog filters it as the user types.
#[tauri::command]
fn drivers(wb: State<'_, Workbench>) -> Vec<DriverInfo> {
    wb.drivers("")
}

#[tauri::command]
fn form_defaults(wb: State<'_, Workbench>) -> FormDefaults {
    wb.form_defaults()
}

/// The draft after picking a driver: its dialect, and `localhost` as host if none was typed.
#[tauri::command]
fn select_driver(mut draft: Draft, id: String) -> Draft {
    draft.select_driver(&id);
    draft
}

#[tauri::command]
async fn add_source(wb: State<'_, Workbench>, draft: Draft) -> Result<AddedSource, String> {
    wb.add_source(&draft)
}

#[tauri::command]
fn edit_source(
    wb: State<'_, Workbench>,
    name: String,
) -> Result<rowcraft_ui_model::workbench::SourceEditDefaults, String> {
    wb.edit_source(&name)
}

#[tauri::command]
async fn update_source(
    wb: State<'_, Workbench>,
    original_name: String,
    draft: Draft,
) -> Result<AddedSource, String> {
    wb.update_source(&original_name, &draft)
}

#[tauri::command]
async fn test_connection(
    wb: State<'_, Workbench>,
    draft: Draft,
    original_name: Option<String>,
) -> Result<(), String> {
    wb.test_source_connection(&draft, original_name.as_deref()).await
}

#[tauri::command]
async fn edit_ssh_config(wb: State<'_, Workbench>, name: String) -> Result<Draft, String> {
    wb.edit_ssh_config(&name)
}

#[tauri::command]
async fn update_ssh_config(
    wb: State<'_, Workbench>,
    name: String,
    draft: Draft,
) -> Result<Vec<String>, String> {
    wb.update_ssh_config(&name, &draft)
}

#[tauri::command]
async fn save_ssh_config(wb: State<'_, Workbench>, draft: Draft) -> Result<Vec<String>, String> {
    wb.save_ssh_config(&draft)
}

#[tauri::command]
async fn connect(
    wb: State<'_, Workbench>,
    name: String,
    reconnect: Option<bool>,
) -> Result<String, String> {
    if reconnect.unwrap_or(false) { wb.reconnect(&name).await } else { wb.connect(&name).await }
}

#[tauri::command]
async fn run_query(
    wb: State<'_, Workbench>,
    statement: String,
    schema: Option<String>,
    show_all: Option<bool>,
    confirmed: Option<bool>,
) -> Result<QueryOutput, String> {
    wb.run_guarded(
        &statement,
        schema.as_deref(),
        show_all.unwrap_or(false),
        confirmed.unwrap_or(false),
    )
    .await
}

#[tauri::command]
async fn cancel_query(wb: State<'_, Workbench>) -> Result<bool, String> {
    Ok(wb.cancel_query().await)
}

#[tauri::command]
fn remove_source(wb: State<'_, Workbench>, name: String) -> Result<Vec<SourceSummary>, String> {
    wb.remove_source(&name)
}

#[tauri::command]
async fn introspect(wb: State<'_, Workbench>) -> Result<Catalog, String> {
    wb.introspect().await
}

#[tauri::command]
async fn apply_row_changes(
    wb: State<'_, Workbench>,
    schema: String,
    table: String,
    columns: Vec<String>,
    changes: rowcraft_ui_model::workbench::RowChanges,
) -> Result<QueryOutput, String> {
    wb.apply_row_changes(&schema, &table, &columns, &changes).await
}

#[tauri::command]
fn preview_statement(
    wb: State<'_, Workbench>,
    schema: String,
    table: String,
) -> Result<String, String> {
    wb.preview_statement(&schema, &table)
}

#[tauri::command]
async fn ai_settings() -> Result<rowcraft_ui_model::ai::AiSettingsView, String> {
    tauri::async_runtime::spawn_blocking(|| {
        rowcraft_ui_model::ai::load(&rowcraft_ui_model::ai::settings_path())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn save_ai_settings(
    settings: rowcraft_ui_model::ai::AiSettings,
    api_key: Option<String>,
    clear_api_key: bool,
) -> Result<rowcraft_ui_model::ai::AiSettingsView, String> {
    tauri::async_runtime::spawn_blocking(move || {
        rowcraft_ui_model::ai::save(
            &rowcraft_ui_model::ai::settings_path(),
            settings,
            api_key,
            clear_api_key,
        )
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn ai_models(
    settings: rowcraft_ui_model::ai::AiSettings,
    api_key: Option<String>,
) -> Result<Vec<rowcraft_ui_model::ai::AiModel>, String> {
    rowcraft_ui_model::ai::models(
        &rowcraft_ui_model::ai::settings_path(),
        &settings,
        api_key.as_deref(),
    )
    .await
}

#[tauri::command]
async fn ai_complete(
    messages: Vec<rowcraft_ui_model::ai::AiMessage>,
    tools_enabled: Option<bool>,
    model: Option<String>,
) -> Result<rowcraft_ui_model::ai::AiReply, String> {
    rowcraft_ui_model::ai::complete(
        &rowcraft_ui_model::ai::settings_path(),
        &messages,
        tools_enabled.unwrap_or(false),
        model.as_deref(),
    )
    .await
}

#[tauri::command]
async fn ai_read_schema(
    wb: State<'_, Workbench>,
    source: String,
    schema: Option<String>,
) -> Result<Catalog, String> {
    wb.ai_schema(&source, schema.as_deref()).await
}

#[tauri::command]
async fn ai_readonly_query(
    wb: State<'_, Workbench>,
    source: String,
    schema: Option<String>,
    statement: String,
) -> Result<QueryOutput, String> {
    wb.ai_query(&source, schema.as_deref(), &statement).await
}

async fn router_status(
    router: Arc<ai_router::RouterManager>,
    base_url: Option<String>,
) -> Result<ai_router::RouterStatus, String> {
    let mut status = tauri::async_runtime::spawn_blocking(move || router.status())
        .await
        .map_err(|e| e.to_string())??;
    if !status.running && !status.starting {
        let mut settings =
            rowcraft_ui_model::ai::load(&rowcraft_ui_model::ai::settings_path())?.settings;
        if let Some(base_url) = base_url {
            settings.base_url = base_url;
        }
        if rowcraft_ui_model::ai::gateway_running(&settings).await? {
            status.running = true;
            status.error = None;
            status.managed = false;
            status.version = None;
            let base_url = rowcraft_ui_model::ai::normalize(&settings)?.base_url;
            let target = base_url.clone();
            status.pid = tauri::async_runtime::spawn_blocking(move || {
                ai_router::RouterManager::external_pid(&target)
            })
            .await
            .map_err(|e| e.to_string())?
            .unwrap_or(None);
            status.base_url = Some(base_url);
        }
    }
    Ok(status)
}

#[tauri::command]
async fn ai_router_status(
    router: State<'_, Arc<ai_router::RouterManager>>,
    base_url: Option<String>,
) -> Result<ai_router::RouterStatus, String> {
    router_status(Arc::clone(router.inner()), base_url).await
}

#[tauri::command]
async fn start_ai_router(
    router: State<'_, Arc<ai_router::RouterManager>>,
    base_url: String,
) -> Result<ai_router::RouterStatus, String> {
    ensure_router(Arc::clone(router.inner()), base_url).await
}

/// Starts the local router unless something already answers at `base_url`.
async fn ensure_router(
    router: Arc<ai_router::RouterManager>,
    base_url: String,
) -> Result<ai_router::RouterStatus, String> {
    let current = router_status(Arc::clone(&router), Some(base_url.clone())).await?;
    if current.running {
        return Ok(current);
    }
    tauri::async_runtime::spawn_blocking(move || router.start(&base_url))
        .await
        .map_err(|e| e.to_string())?
}

/// Starts the local router with the app, so the assistant is ready when it is opened. Only an
/// installed router is started: launching the app never downloads anything. A failure is kept in
/// the router status, which the assistant shows.
async fn auto_start_router(router: Arc<ai_router::RouterManager>) {
    let Ok(view) = rowcraft_ui_model::ai::load(&rowcraft_ui_model::ai::settings_path()) else {
        return;
    };
    let base_url = view.settings.base_url;
    if view.settings.auto_start && router.installed() && base_url.starts_with("http://") {
        let _ = ensure_router(router, base_url).await;
    }
}

/// One click: start the local router if needed, create its gateway key and choose a model.
#[tauri::command]
async fn ai_auto_setup(
    router: State<'_, Arc<ai_router::RouterManager>>,
) -> Result<rowcraft_ui_model::ai::AiSettingsView, String> {
    let base_url =
        rowcraft_ui_model::ai::load(&rowcraft_ui_model::ai::settings_path())?.settings.base_url;
    ensure_router(Arc::clone(router.inner()), base_url).await?;
    rowcraft_ui_model::ai::prepare(&rowcraft_ui_model::ai::settings_path()).await
}

#[tauri::command]
async fn stop_ai_router(
    router: State<'_, Arc<ai_router::RouterManager>>,
    base_url: Option<String>,
) -> Result<ai_router::RouterStatus, String> {
    let router = Arc::clone(router.inner());
    let base_url = match base_url {
        Some(url) => url,
        None => {
            rowcraft_ui_model::ai::load(&rowcraft_ui_model::ai::settings_path())?.settings.base_url
        }
    };
    tauri::async_runtime::spawn_blocking(move || {
        if router.status()?.managed { router.stop() } else { router.stop_external(&base_url) }
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn open_ai_dashboard(settings: rowcraft_ui_model::ai::AiSettings) -> Result<(), String> {
    let url = rowcraft_ui_model::ai::dashboard_url(&settings)?;
    tauri::async_runtime::spawn_blocking(move || {
        #[cfg(target_os = "macos")]
        let status = std::process::Command::new("open").arg(&url).status();
        #[cfg(target_os = "windows")]
        let status = std::process::Command::new("rundll32")
            .args(["url.dll,FileProtocolHandler", &url])
            .status();
        #[cfg(not(any(target_os = "macos", target_os = "windows")))]
        let status = std::process::Command::new("xdg-open").arg(&url).status();
        status
            .map_err(|e| format!("Could not open the router dashboard: {e}"))?
            .success()
            .then_some(())
            .ok_or_else(|| "Could not open the router dashboard.".to_owned())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// The webview ignores `<a download>`, so exports are written here: into the user's Downloads
/// folder, never overwriting an earlier export. Returns the saved path for the frontend toast.
#[tauri::command]
async fn save_export(file_name: String, contents: String) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let directory = downloads_dir();
        std::fs::create_dir_all(&directory)
            .map_err(|e| format!("Could not create {}: {e}", directory.display()))?;
        let path = unique_path(&directory, &safe_file_name(&file_name));
        std::fs::write(&path, contents)
            .map_err(|e| format!("Could not save {}: {e}", path.display()))?;
        Ok(path.display().to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Selects a saved file in Finder / Explorer, or opens its folder elsewhere.
#[tauri::command]
async fn reveal_file(path: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        #[cfg(target_os = "macos")]
        let status = std::process::Command::new("open").args(["-R", &path]).status();
        #[cfg(target_os = "windows")]
        let status = std::process::Command::new("explorer").arg(format!("/select,{path}")).status();
        #[cfg(not(any(target_os = "macos", target_os = "windows")))]
        let status = std::process::Command::new("xdg-open")
            .arg(std::path::Path::new(&path).parent().unwrap_or(std::path::Path::new("/")))
            .status();
        status.map(|_| ()).map_err(|e| format!("Could not show {path}: {e}"))
    })
    .await
    .map_err(|e| e.to_string())?
}

fn downloads_dir() -> std::path::PathBuf {
    let home = std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(std::path::PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    home.join("Downloads")
}

fn safe_file_name(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| if c.is_control() || r#"/\:*?"<>|"#.contains(c) { '_' } else { c })
        .collect();
    let cleaned = cleaned.trim().trim_start_matches('.');
    if cleaned.is_empty() { "results.csv".to_owned() } else { cleaned.to_owned() }
}

/// `name.csv`, then `name (1).csv`, `name (2).csv`, … — the first one that does not exist.
fn unique_path(directory: &std::path::Path, name: &str) -> std::path::PathBuf {
    let candidate = directory.join(name);
    if !candidate.exists() {
        return candidate;
    }
    let (stem, extension) = match name.rsplit_once('.') {
        Some((stem, ext)) if !stem.is_empty() => (stem, format!(".{ext}")),
        _ => (name, String::new()),
    };
    (1..)
        .map(|n| directory.join(format!("{stem} ({n}){extension}")))
        .find(|path| !path.exists())
        .unwrap_or(candidate)
}

/// Serves MCP on stdio for an AI client that launched this executable with `mcp`. Returns the
/// process exit code; stdout carries protocol messages only.
pub fn run_mcp(allow_write: bool) -> i32 {
    let engine = Arc::new(Engine::new(rowcraft_registry::default_registry()));
    for warning in rowcraft_config::register_custom_drivers() {
        eprintln!("rowcraft: warning: drivers.toml: {warning}");
    }
    let options =
        rowcraft_mcp::Options { datasources: rowcraft_config::datasources_path(), allow_write };
    match tauri::async_runtime::block_on(rowcraft_mcp::serve_stdio(engine, options)) {
        Ok(()) => 0,
        Err(e) => {
            eprintln!("rowcraft: MCP server stopped: {e}");
            1
        }
    }
}

#[derive(serde::Serialize)]
struct McpClientStatus {
    id: &'static str,
    label: &'static str,
    installed: bool,
    registered: bool,
}

#[derive(serde::Serialize)]
struct McpStatus {
    clients: Vec<McpClientStatus>,
    /// What a client runs to start the server.
    command: Vec<String>,
    /// `mcpServers` JSON for clients Rowcraft cannot register with itself.
    config_json: String,
}

fn mcp_status_for(allow_write: bool) -> Result<McpStatus, String> {
    use rowcraft_mcp::install;
    let exe =
        std::env::current_exe().map_err(|e| format!("cannot find the app executable: {e}"))?;
    let command = install::server_command(&exe, allow_write);
    let clients = install::Client::ALL
        .into_iter()
        .map(|client| {
            let installed = install::find(client).is_some();
            McpClientStatus {
                id: client.id(),
                label: client.label(),
                installed,
                registered: installed && install::is_registered(client),
            }
        })
        .collect();
    Ok(McpStatus { clients, config_json: install::config_json(&command), command })
}

fn mcp_client(id: &str) -> Result<rowcraft_mcp::install::Client, String> {
    rowcraft_mcp::install::Client::parse(id).ok_or_else(|| format!("unknown AI client `{id}`"))
}

/// Which AI clients are installed and already connected to Rowcraft.
#[tauri::command]
async fn mcp_status(allow_write: bool) -> Result<McpStatus, String> {
    tauri::async_runtime::spawn_blocking(move || mcp_status_for(allow_write))
        .await
        .map_err(|e| e.to_string())?
}

/// Connects an AI client to this app's MCP server (replacing an earlier connection).
#[tauri::command]
async fn mcp_connect(client: String, allow_write: bool) -> Result<McpStatus, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let client = mcp_client(&client)?;
        let exe =
            std::env::current_exe().map_err(|e| format!("cannot find the app executable: {e}"))?;
        let command = rowcraft_mcp::install::server_command(&exe, allow_write);
        rowcraft_mcp::install::register(client, "user", &command)?;
        mcp_status_for(allow_write)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn mcp_disconnect(client: String, allow_write: bool) -> Result<McpStatus, String> {
    tauri::async_runtime::spawn_blocking(move || {
        rowcraft_mcp::install::unregister(mcp_client(&client)?, "user")?;
        mcp_status_for(allow_write)
    })
    .await
    .map_err(|e| e.to_string())?
}

pub fn run() {
    let engine = Arc::new(Engine::new(rowcraft_registry::default_registry()));
    // Before anything reads the driver catalog.
    let driver_warnings = rowcraft_config::register_custom_drivers();
    let workbench = Workbench::open(engine, Paths::default(), driver_warnings);

    tauri::Builder::default()
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .manage(workbench)
        .manage(Arc::new(ai_router::RouterManager::new(
            rowcraft_config::config_dir().join("ai-router"),
        )))
        .invoke_handler(tauri::generate_handler![
            ai_read_schema,
            ai_readonly_query,
            ai_settings,
            save_ai_settings,
            ai_models,
            ai_complete,
            ai_router_status,
            start_ai_router,
            ai_auto_setup,
            mcp_status,
            mcp_connect,
            mcp_disconnect,
            stop_ai_router,
            open_ai_dashboard,
            bootstrap,
            source_properties,
            edit_source,
            update_source,
            import_sqlite,
            import_jdbc_jar,
            drivers,
            driver_package,
            downloaded_drivers,
            remove_downloaded_driver,
            download_driver,
            open_driver_vendor,
            driver_settings,
            save_driver,
            remove_driver,
            form_defaults,
            select_driver,
            add_source,
            test_connection,
            save_ssh_config,
            edit_ssh_config,
            update_ssh_config,
            connect,
            run_query,
            cancel_query,
            remove_source,
            introspect,
            apply_row_changes,
            preview_statement,
            save_export,
            reveal_file,
        ])
        .setup(|app| {
            let router = Arc::clone(app.state::<Arc<ai_router::RouterManager>>().inner());
            tauri::async_runtime::spawn(auto_start_router(router));
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("failed to build the Rowcraft desktop app")
        .run(|app, event| {
            if matches!(event, tauri::RunEvent::Exit) {
                // Closing the window must not leave a statement running on the server.
                let workbench = app.state::<Workbench>();
                tauri::async_runtime::block_on(async {
                    let limit = std::time::Duration::from_secs(3);
                    let _ = tokio::time::timeout(limit, workbench.cancel_query()).await;
                });
                let _ = app.state::<Arc<ai_router::RouterManager>>().stop();
            }
        });
}
