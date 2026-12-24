mod certificate;

/// Opens the app's window. Android reuses this entry point later.
#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_notification::init())
        .invoke_handler(tauri::generate_handler![certificate::certificate_invalid])
        .run(tauri::generate_context!())
        .expect("error while running the Rahvo app");
}
