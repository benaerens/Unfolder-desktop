// Papercraft Unfolder — thin Tauri shell around the self-contained web app in ../src.
// The only native integration is opening a double-clicked project file (.pap or .pdo).
// The OS hands us the path as an argument (Windows/Linux) or via RunEvent::Opened
// (macOS); we read the file as BYTES and PUSH them (base64-encoded) into the webview
// by setting window.__pcPendingPapData = {name, b64}, which the injected JS bridge
// (see build_payload.py) picks up once the web app is ready and feeds to PC.handleFile.
// Bytes (not a UTF-8 string) because .pdo is a binary format — reading it with
// read_to_string would corrupt/refuse it. Pushing via eval avoids any dependency on
// the JS invoke API being available/permitted.

use std::sync::Mutex;
use tauri::Manager;

/// A model file captured before the webview existed (cold start), consumed on first load.
/// Stored as (filename, base64 of the raw bytes).
struct PendingPap(Mutex<Option<(String, String)>>);

/// True if the path ends in one of our openable project extensions.
fn is_model_path(p: &std::path::Path) -> bool {
    p.extension()
        .map(|e| e.eq_ignore_ascii_case("pap") || e.eq_ignore_ascii_case("pdo"))
        .unwrap_or(false)
}

/// Standard base64 (with padding) of arbitrary bytes. Hand-rolled to avoid adding a
/// dependency; the browser's atob() decodes this exactly.
fn base64_encode(data: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity((data.len() + 2) / 3 * 4);
    for chunk in data.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = *chunk.get(1).unwrap_or(&0) as u32;
        let b2 = *chunk.get(2).unwrap_or(&0) as u32;
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(T[((n >> 18) & 63) as usize] as char);
        out.push(T[((n >> 12) & 63) as usize] as char);
        out.push(if chunk.len() > 1 { T[((n >> 6) & 63) as usize] as char } else { '=' });
        out.push(if chunk.len() > 2 { T[(n & 63) as usize] as char } else { '=' });
    }
    out
}

/// Read a model file as bytes and return (filename, base64). None on any read failure.
fn read_model(path: &std::path::Path) -> Option<(String, String)> {
    let bytes = std::fs::read(path).ok()?;
    let name = path.file_name()?.to_string_lossy().to_string();
    Some((name, base64_encode(&bytes)))
}

/// Find the first .pap/.pdo argument (skipping argv[0]) and return (filename, base64).
/// Uses OsStr so a non-UTF-8 path never panics (std::env::args() would).
fn find_model<I, S>(args: I) -> Option<(String, String)>
where
    I: IntoIterator<Item = S>,
    S: AsRef<std::ffi::OsStr>,
{
    for a in args.into_iter().skip(1) {
        let p = std::path::Path::new(a.as_ref());
        if is_model_path(p) {
            if let Some(r) = read_model(p) {
                return Some(r);
            }
        }
    }
    None
}

/// JS that stashes a model file for the bridge to load. Safe: serde_json emits a valid
/// JS literal, and b64 is ASCII-only.
fn push_pap_js(name: &str, b64: &str) -> String {
    let obj = serde_json::json!({ "name": name, "b64": b64 });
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
        .map(|(name, b64)| serde_json::json!({ "name": name, "b64": b64 }))
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    // Cold start: the OS passed the model path as an argument.
    let initial = find_model(std::env::args_os());

    let builder = tauri::Builder::default();

    // Warm start: a second launch (double-click while open) forwards its args here.
    #[cfg(desktop)]
    let builder = builder.plugin(tauri_plugin_single_instance::init(|app, argv, _cwd| {
        if let Some((name, b64)) = find_model(argv) {
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.set_focus();
                let _ = w.eval(&push_pap_js(&name, &b64));
            }
        }
    }));

    builder
        .manage(PendingPap(Mutex::new(initial)))
        .invoke_handler(tauri::generate_handler![pap_take_pending])
        // On the first page load, push any cold-start model into the webview.
        .on_page_load(|webview, _payload| {
            let taken = webview
                .app_handle()
                .try_state::<PendingPap>()
                .and_then(|s| s.0.lock().ok().and_then(|mut g| g.take()));
            if let Some((name, b64)) = taken {
                let _ = webview.eval(&push_pap_js(&name, &b64));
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
                            if is_model_path(&path) {
                                if let Some((name, b64)) = read_model(&path) {
                                    if let Some(w) = _app.get_webview_window("main") {
                                        let _ = w.eval(&push_pap_js(&name, &b64));
                                    }
                                }
                            }
                        }
                    }
                }
            }
        });
}
