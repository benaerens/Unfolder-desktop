// Papercraft Unfolder — thin Tauri shell around the self-contained web app in ../src.
// The web app is otherwise self-contained; the only native integration is opening a
// double-clicked .pap project file:
//   * cold start (app closed)  → the OS passes the path in argv (Windows/Linux) or
//                                via RunEvent::Opened (macOS); stored as "pending"
//                                and pulled by the web app once it is ready.
//   * warm start (app running) → single-instance (Windows/Linux) / RunEvent::Opened
//                                (macOS) forwards the path to the live window as an
//                                "open-pap" event.
// The web side loads the file through PC.handleFile (see the bridge injected by
// build_payload.py).

use std::sync::Mutex;
use tauri::{Emitter, Manager};

/// Holds a .pap file (filename, JSON text) captured before the webview was ready.
struct PendingPap(Mutex<Option<(String, String)>>);

fn read_pap(path: &std::path::Path) -> Option<(String, String)> {
    let text = std::fs::read_to_string(path).ok()?;
    let name = path.file_name()?.to_string_lossy().to_string();
    Some((name, text))
}

/// Scan a process argument list for a readable .pap file and return (name, text).
fn pap_from_args(args: &[String]) -> Option<(String, String)> {
    for a in args.iter().skip(1) {
        let p = std::path::Path::new(a);
        let is_pap = p
            .extension()
            .map(|e| e.eq_ignore_ascii_case("pap"))
            .unwrap_or(false);
        if is_pap && p.is_file() {
            if let Some(r) = read_pap(p) {
                return Some(r);
            }
        }
    }
    None
}

/// Called by the web app once it is ready; returns and clears any pending .pap.
#[tauri::command]
fn pap_take_pending(state: tauri::State<'_, PendingPap>) -> Option<serde_json::Value> {
    state
        .0
        .lock()
        .ok()
        .and_then(|mut g| g.take())
        .map(|(name, text)| serde_json::json!({ "name": name, "text": text }))
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let args: Vec<String> = std::env::args().collect();
    let initial = pap_from_args(&args);

    let builder = tauri::Builder::default();

    // Reuse the running window when a .pap is double-clicked while the app is open.
    #[cfg(desktop)]
    let builder = builder.plugin(tauri_plugin_single_instance::init(|app, argv, _cwd| {
        if let Some((name, text)) = pap_from_args(&argv) {
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.set_focus();
                let _ = w.emit("open-pap", serde_json::json!({ "name": name, "text": text }));
            }
        }
    }));

    builder
        .manage(PendingPap(Mutex::new(initial)))
        .invoke_handler(tauri::generate_handler![pap_take_pending])
        .build(tauri::generate_context!())
        .expect("error while building Papercraft Unfolder")
        .run(|_app, _event| {
            // macOS delivers opened documents as an application event, not argv.
            #[cfg(target_os = "macos")]
            {
                if let tauri::RunEvent::Opened { urls } = &_event {
                    for url in urls {
                        if let Ok(path) = url.to_file_path() {
                            let is_pap = path
                                .extension()
                                .map(|e| e.eq_ignore_ascii_case("pap"))
                                .unwrap_or(false);
                            if !is_pap {
                                continue;
                            }
                            if let Some((name, text)) = read_pap(&path) {
                                if let Some(state) = _app.try_state::<PendingPap>() {
                                    if let Ok(mut g) = state.0.lock() {
                                        *g = Some((name.clone(), text.clone()));
                                    }
                                }
                                if let Some(w) = _app.get_webview_window("main") {
                                    let _ = w
                                        .emit("open-pap", serde_json::json!({ "name": name, "text": text }));
                                }
                            }
                        }
                    }
                }
            }
        });
}
