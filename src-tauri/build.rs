fn main() {
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(
        tauri_build::AppManifest::new().commands(&[
            "manage",
            "automate",
            "media",
            "threads",
            "routing",
            "configure",
            "decide",
            "usage",
            "create_thread",
            "change_thread",
            "pick_text",
            "credential",
            "send_turn",
            "stop_turn",
        ]),
    ))
    .expect("FreeBot build failed");
}
