// Papercraft Unfolder — thin Tauri shell around the self-contained web app in ../src.
// The app makes no Tauri IPC calls; this just hosts it in a native window.

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .run(tauri::generate_context!())
        .expect("error while running Papercraft Unfolder");
}
