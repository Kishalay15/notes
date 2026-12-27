# Notey

Offline-first native notes app for Linux, Windows, macOS, and Android, built around a shared Rust core (`m0/`).

## Find notes by date

Every note has a date under its title. It starts as the day you first write in the note, and you can change it. Type a date in the search box, or pick one with its calendar button:

| What you want | You can type |
|---|---|
| Today or yesterday | `today`, `yesterday` |
| One exact day | `25 Dec 2026`, `25/12/2026`, `December 25th 2026`, `Dec 25, 2026`, `25/12/26`, `25-12-2026`, `2026-12-25` |
| That day in every year | `25 Dec`, `25 December`, `Dec 25`, `25/12` |
| A whole month | `Dec 2026`, `December 2026`, `2026 Dec` |

With numbers, the day comes first: `5/12/2026` is 5 December.

## Formatting

Buttons format the current line or the selected text. Tap one again to turn it off.

| Always visible | Under More |
|---|---|
| Heading, Bullets, Numbers, Checklist, Bold, Italic | Quote, Crossed out, Link, Dividing line, Move in, Move out |

Notes are still plain Markdown files, but the symbols stay hidden while you write. Starting a line with `- `, `1. `, `# ` or `> ` works too. On desktop, bold and italic words look plain while you edit their paragraph.

## Updates

From 0.1.0-beta.4 on, the installed app looks for a newer release on GitHub when it opens and every 6 hours after that. A popup then offers **Update now** or **Not now**. Betas are only offered to people already using one. After **Not now** it asks again in 3 days, and an **Update** button stays in All Notes until then.

The check only asks GitHub for the public list of releases. Notes and names are never sent. Every download is compared with the checksum GitHub lists for it before it is installed. On Windows the updated file keeps its old name, so the version in the name can be out of date.

## Layout

| Path | Contents |
|---|---|
| `m0/core/` | Shared Rust library (atomic Markdown + JSON vault, SQLite FTS5 search, 200-step undo/redo, Trash, ZIP backup/restore, `.md` export, Markdown edit commands) |
| `m0/ffi/` | UniFFI bridge exposing the core to Android |
| `m0/desktop/` | Slint desktop app (Linux/Windows/macOS) |
| `m0/android/` | Kotlin + Jetpack Compose Android app (`arm64-v8a`, `x86_64`) |
| `m0/assets/` | Bundled fonts (Pixelify Sans, JetBrains Mono), logos and SVG icons |
| `m0/tools/` | Helper scripts (`android-core.sh`, `phone-smoke.py`) |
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

## Credits

The desktop app is made with [Slint](https://slint.dev), used under its [royalty-free licence](https://github.com/slint-ui/slint/blob/master/LICENSES/LicenseRef-Slint-Royalty-free-2.0.md).

[![Made with Slint](m0/assets/MadeWithSlint-logo-whitebg.png)](https://slint.dev)
