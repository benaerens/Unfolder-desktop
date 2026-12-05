// Papercraft Unfolder — thin Tauri shell around the self-contained web app in ../src.
// The only native integration is opening a double-clicked .pap project file. The OS
// hands us the path as an argument (Windows/Linux) or via RunEvent::Opened (macOS);
// we read the file and PUSH its contents into the webview by setting
// window.__pcPendingPapData, which the injected JS bridge (see build_payload.py)
// picks up once the web app is ready and feeds to PC.handleFile. Pushing via eval
// avoids any dependency on the JS invoke API being available/permitted.

use std::sync::Mutex;
use tauri::Manager;

/// A .pap captured before the webview existed (cold start), consumed on first page load.
struct PendingPap(Mutex<Option<(String, String)>>);

fn read_pap(path: &std::path::Path) -> Option<(String, String)> {
    let text = std::fs::read_to_string(path).ok()?;
    let name = path.file_name()?.to_string_lossy().to_string();
    Some((name, text))
}

/// Find the first .pap argument (skipping argv[0]) and return (filename, JSON text).
/// Uses OsStr so a non-UTF-8 path never panics (std::env::args() would).
fn find_pap<I, S>(args: I) -> Option<(String, String)>
where
    I: IntoIterator<Item = S>,
    S: AsRef<std::ffi::OsStr>,
{
    for a in args.into_iter().skip(1) {
        let p = std::path::Path::new(a.as_ref());
        let is_pap = p
            .extension()
            .map(|e| e.eq_ignore_ascii_case("pap"))
            .unwrap_or(false);
        if is_pap {
            if let Some(r) = read_pap(p) {
                return Some(r);
            }
        }
    }
    None
}

/// JS that stashes a .pap for the bridge to load. Safe: serde_json emits a valid JS literal.
fn push_pap_js(name: &str, text: &str) -> String {
    let obj = serde_json::json!({ "name": name, "text": text });
    format!("window.__pcPendingPapData = {};", obj)
}

/// Fallback pull path: the bridge may also invoke this once, if eval ever misses.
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
    // Cold start: the OS passed the .pap path as an argument.
    let initial = find_pap(std::env::args_os());

    let builder = tauri::Builder::default();

    // Warm start: a second launch (double-click while open) forwards its args here.
    #[cfg(desktop)]
    let builder = builder.plugin(tauri_plugin_single_instance::init(|app, argv, _cwd| {
        if let Some((name, text)) = find_pap(argv) {
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.set_focus();
                let _ = w.eval(&push_pap_js(&name, &text));
            }
        }
    }));

    builder
        .manage(PendingPap(Mutex::new(initial)))
        .invoke_handler(tauri::generate_handler![pap_take_pending])
        // On the first page load, push any cold-start .pap into the webview.
        .on_page_load(|webview, _payload| {
            let taken = webview
                .app_handle()
                .try_state::<PendingPap>()
                .and_then(|s| s.0.lock().ok().and_then(|mut g| g.take()));
            if let Some((name, text)) = taken {
                let _ = webview.eval(&push_pap_js(&name, &text));
            }
        })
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
                            if is_pap {
                                if let Some((name, text)) = read_pap(&path) {
                                    if let Some(w) = _app.get_webview_window("main") {
                                        let _ = w.eval(&push_pap_js(&name, &text));
                                    }
                                }
                            }
                        }
                    }
                }
            }
        });
}
