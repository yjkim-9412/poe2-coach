# Contributing to POE2 AI Coach

Thank you for your interest in contributing to **POE2 AI Coach**!

## Fair-Play & Privacy Boundaries

Before proposing a feature, please make sure it stays strictly within the project's non-negotiable boundaries:

- **No memory reading, game file modification, screen capture/OCR, or automated game input** (macros, simulated keystrokes, or mouse clicks).
- **No background clipboard polling.** Clipboard reads happen only once in direct response to an explicit user hotkey or button press.
- **No API keys stored and no surprise billing.** AI features invoke the user's own signed-in CLI (`claude`, `codex`, `agy`) with API-key environment variables stripped.
- **No personal identifiers sent to AI.** Character names, account identifiers, and raw PoB export codes remain local.

## Prerequisites

- **OS:** Windows 10/11 (x64)
- **Rust:** `1.94.1` or newer (`x86_64-pc-windows-msvc` + Visual Studio C++ Build Tools)
- **Node.js:** `24+` (with `npm`)
- **WebView2 Runtime** (pre-installed on Windows 11)

## Local Development

```bash
npm install
npm run tauri dev
```

## Testing & Verification

Run all checks before opening a pull request:

```bash
npm run build
npm test
cargo test --workspace
git diff --check
```

> Note: Three Rust tests are marked `#[ignore]` by default (two live AI CLI integration checks and one pending a real Korean death-log line). All remaining unit and integration tests should pass.

## Localization Guidelines (`en` / `ko`)

POE2 AI Coach ships with live English (`en`) and Korean (`ko`) switching across both windows, the Windows system tray, Rust core messages, CLI output, and AI prompts:

- **Frontend:** Add new UI strings to **both** [`src/shared/locales/en.json`](./src/shared/locales/en.json) and [`src/shared/locales/ko.json`](./src/shared/locales/ko.json), and keep [`docs/i18n/locales/frontend.en.json`](./docs/i18n/locales/frontend.en.json) in sync (verified automatically by `src/shared/i18n.test.tsx`).
- **Rust (`coach-core`, `coach-cli`, `src-tauri`):** Use `tr!`, `tr_format!`, and `tr_count!` from `crates/coach-core/src/i18n.rs`.
- **Game Client Parsers:** Keep both English (`Client.txt`) and Korean Kakao (`KakaoClient.txt`) parsers intact in `item.rs`, `log.rs`, `orbs.rs`, `mods.rs`, and `gear.rs`.

## Updating Game Data for a New POE2 Patch

Regenerate bundled snapshots rather than hand-editing generated JSON files:

```bash
node tools/gen-data.mjs
node tools/gen-mods.mjs
node tools/gen-tree.mjs
node tools/gen-icons.mjs
```

Verify that the corresponding `SOURCES.md` files are updated and that `cargo test --workspace` and `npm test` pass after refreshing data.

## Windows releases

Keep the version in the npm package, Tauri configuration, Rust workspace crates and lockfiles in sync. After CI passes, push a matching tag such as `v0.1.1`. The Windows release workflow runs the tests, bundles the app and CLI, and attaches the x64 installer to a GitHub release draft. Verify the installer and its SHA-256 checksum, then add release notes in Korean and English before publishing.

## Pull Request Checklist

- Keep changes focused and add regression tests for bug fixes or new behavior.
- Avoid committing personal file paths, build logs, or local PoB character codes.
- Ensure `npm run build`, `npm test`, and `cargo test --workspace` pass cleanly.
