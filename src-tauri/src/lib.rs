//! The Sangbook desktop shell.
//!
//! Everything the app does lives in `sangbook-core`; this crate hosts the
//! window, forwards `call` to the core dispatcher on a worker thread, and adds
//! the few things only a desktop shell can do (open a file, print).

use sangbook_core::api::{App, AppConfig};
use sangbook_core::error::ApiError;
use serde_json::{json, Value};
use std::sync::Arc;
use tauri::{Manager, State};
use tauri_plugin_opener::OpenerExt;

struct Core(Arc<App>);

/// Runs one core command. Errors come back as `{ code, message }`.
#[tauri::command]
async fn call(core: State<'_, Core>, cmd: String, args: Option<Value>) -> Result<Value, ApiError> {
    let app = core.0.clone();
    tauri::async_runtime::spawn_blocking(move || app.call(&cmd, args.unwrap_or_else(|| json!({}))))
        .await
        .map_err(|e| ApiError { code: "INTERNAL".into(), message: e.to_string() })?
}

/// Opens a saved file (PDF, CSV) in the system's default app.
#[tauri::command]
fn open_path(app: tauri::AppHandle, path: String) -> Result<(), String> {
    app.opener().open_path(path, None::<&str>).map_err(|e| e.to_string())
}

/// Shows a saved file in the file manager.
#[tauri::command]
fn reveal_path(app: tauri::AppHandle, path: String) -> Result<(), String> {
    app.opener().reveal_item_in_dir(path).map_err(|e| e.to_string())
}

/// Opens the system print dialog for the current page (receipts).
#[tauri::command]
fn print_page(window: tauri::WebviewWindow) -> Result<(), String> {
    window.print().map_err(|e| e.to_string())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.unminimize();
                let _ = w.set_focus();
            }
        }))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_window_state::Builder::default().build())
        .setup(|app| {
            let data_dir = match std::env::var_os("SANGBOOK_DATA_DIR") {
                Some(d) => d.into(),
                None => app.path().app_data_dir()?,
            };
            log::info!("Sangbook {} — ledger in {}", sangbook_core::version::full(), data_dir.display());
            let mut cfg = AppConfig::new(data_dir);
            cfg.shell = "desktop".into();
            let core = App::new(cfg).map_err(|e| Box::new(std::io::Error::other(e.to_string())) as Box<dyn std::error::Error>)?;
            app.manage(Core(Arc::new(core)));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![call, open_path, reveal_path, print_page])
        .run(tauri::generate_context!())
        .expect("error while running Sangbook");
}
