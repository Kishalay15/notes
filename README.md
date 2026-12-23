# Notey

Offline-first native notes app for Linux, Windows, macOS, and Android, built around a shared Rust core (`m0/`).

## Layout

| Path | Contents |
|---|---|
| `m0/core/` | Shared Rust library (atomic Markdown + JSON vault, SQLite FTS5 search, 200-step undo/redo, Trash, ZIP backup/restore, `.md` export, Markdown edit commands) |
| `m0/ffi/` | UniFFI bridge exposing core APIs and UTF-16 edit commands to Android |
| `m0/desktop/` | Slint desktop app (Linux/Windows/macOS) |
| `m0/android/` | Kotlin + Jetpack Compose Android app (`arm64-v8a`, `x86_64`) |
| `m0/assets/` | Bundled fonts (Pixelify Sans, JetBrains Mono), logo and SVG icons |
| `m0/tools/` | Helper scripts (`android-core.sh`, `BridgeSmoke.kt`, `phone-smoke.py`) |
| `legacy-web/` | Previous React/Vite web app (kept for migration until retired) |

## Build & test

Run from `m0/` with Rust `1.100.1`. Use disposable vaults (`NOTEY_VAULT="$(mktemp -d)"`) for testing, and `-PnoteyReview` for isolated Android device tests.

```bash
cd m0

# Rust workspace tests (offline, locked)
cargo test --locked --offline --workspace

# 10,000-note optimized benchmark fixture
cargo test --locked --offline --release -p notey-core --test library ten_thousand_notes -- --exact --ignored --nocapture

# Desktop build & run with disposable vault
cargo build --locked --offline -p notey-desktop
NOTEY_VAULT="$(mktemp -d)" cargo run --locked --offline -p notey-desktop

# Android unit tests & debug APK (JDK 17, SDK 35, NDK 27.2.12479018, cargo-ndk 4.1.2)
JAVA_HOME="$HOME/Android/jdk-17" ANDROID_HOME="$HOME/Android/sdk" android/gradlew -p android --max-workers=2 --offline :app:testDebugUnitTest assembleDebug
```
