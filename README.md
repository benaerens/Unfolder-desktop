# Papercraft Unfolder — desktop app

A standalone, installable desktop version of the Papercraft Plaza unfolder. It is
the **exact same app** as the website, packaged as a native program with
[Tauri](https://tauri.app): a small Rust shell that hosts the self-contained web
app (`src/`) in a native OS window. No browser, no account, no internet needed —
everything runs locally.

Installers are produced for **Windows** (`.msi` + `.exe` NSIS), **macOS**
(`.dmg` + `.app`, Apple Silicon and Intel) and **Linux** (`.AppImage` + `.deb`).

## Layout

```
papercraft-desktop/
├── src/                  The offline web app (generated from the WordPress page)
│   ├── index.html        Self-contained — PHP/login/ads stripped, libs vendored
│   └── vendor/           three.js, fflate, loaders, jsPDF, pdf-lib, tabler icons
├── src-tauri/            The native shell
│   ├── Cargo.toml        Rust crate (Tauri v2)
│   ├── tauri.conf.json   Window + bundle/installer config
│   ├── src/{main,lib}.rs Entry point (no custom logic — just hosts src/)
│   ├── capabilities/     Webview permissions (core defaults only)
│   └── icons/            App icons (master icon.png + per-platform sizes)
├── .github/workflows/
│   └── release.yml       CI: builds all 3 platforms' installers
└── build_payload.py      Regenerates src/index.html from page-unfolder.php
```

## Regenerating the web payload

When the website page changes, rebuild the offline payload:

```powershell
python build_payload.py "C:\Users\ben_v\Downloads\page-unfolder.php" src\index.html
```

This strips the PHP/server logic, neutralises the login/account globals, removes
ads + reCAPTCHA, repoints every CDN library at `src/vendor/`, and hides the
online-only UI. The result is a self-contained offline app.

## Building the installers

### Option A — GitHub Actions (recommended; builds all 3 platforms, no local tools)

1. Push this folder to a GitHub repository.
2. Either push a tag to cut a release:
   ```bash
   git tag v1.0.0 && git push origin v1.0.0
   ```
   → CI builds Windows / macOS / Linux installers and attaches them to a **draft
   GitHub Release**. Review it, then publish.
3. …or open the **Actions** tab → *Build installers* → *Run workflow* to build
   without a release (installers are uploaded as downloadable artifacts).

No Rust, Node or Visual Studio needed on your own machine. macOS builds happen on
GitHub's Mac runners (the only legal way to build a Mac app without owning a Mac).

### Option B — build locally (Windows installer only, on this PC)

Requires a one-time toolchain install:
- **Rust** — <https://rustup.rs> (~400 MB)
- **Microsoft C++ Build Tools** (the "Desktop development with C++" workload) —
  <https://visualstudio.microsoft.com/visual-studio-build-tools/> (several GB)
- **WebView2** runtime — preinstalled on Windows 10/11.

Then:

```powershell
cargo install tauri-cli --version "^2.0.0" --locked
cargo tauri build          # run from this folder
```

Installers land in `src-tauri\target\release\bundle\` (`msi\` and `nsis\`).
A local Windows machine can only build the Windows installer — macOS and Linux
installers must come from CI (Option A) or from a machine running that OS.

## Notes

- The app bundles no telemetry and makes no network calls.
- `src/cube.obj` is a tiny sample model used for testing; harmless to ship.
- App identifier: `eu.papercraftplaza.unfolder`.
