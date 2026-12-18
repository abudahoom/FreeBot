#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod agents;
mod commands;
mod db;
mod mcp;
mod orchestrator;
mod providers;
mod workspace;
use commands::*;
use orchestrator::run::Engine;
use tauri::Manager;
fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.unminimize();
                let _ = w.set_focus();
            }
        }))
        .setup(|app| {
            let dir = app.path().config_dir()?.join("FreeBot");
            std::fs::create_dir_all(&dir)?;
            let db = db::open(&dir.join("freebot.db"))?;
            app.manage(std::sync::Mutex::new(Engine {
                db,
                active: Default::default(),
                approvals: Default::default(),
            }));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            agents::manage,
            threads,
            create_thread,
            change_thread,
            routing,
            configure,
            decide,
            usage,
            pick_text,
            credential,
            send_turn,
            stop_turn
        ])
        .run(tauri::generate_context!())
        .expect("Unable to start FreeBot");
}

#[cfg(test)]
mod tests;
