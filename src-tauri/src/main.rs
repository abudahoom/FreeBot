#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod account;
mod agents;
mod automation;
mod commands;
mod db;
mod mcp;
mod media;
mod orchestrator;
mod providers;
mod workspace;
use commands::*;
use orchestrator::run::Engine;
use tauri::Manager;
fn show(app: &tauri::AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
}
fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            show(app);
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
            app.manage(media::Media::default());
            app.manage(account::Account::default());
            let menu = tauri::menu::MenuBuilder::new(app)
                .text("open", "Open FreeBot")
                .separator()
                .text("quit", "Quit FreeBot")
                .build()?;
            let mut tray = tauri::tray::TrayIconBuilder::with_id("scheduler")
                .menu(&menu)
                .tooltip("FreeBot · Schedules");
            if let Some(icon) = app.default_window_icon() {
                tray = tray.icon(icon.clone());
            }
            tray.on_menu_event(|app, event| match event.id().as_ref() {
                "open" => show(app),
                "quit" => app.exit(0),
                _ => {}
            })
            .build(app)?;
            automation::start(app.handle().clone());
            Ok(())
        })
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                if window.label() == "main" {
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            agents::manage,
            account::account,
            providers::codex::chatgpt_login,
            automation::automate,
            media::media,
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
