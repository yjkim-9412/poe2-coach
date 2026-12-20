# Security Policy

## Reporting a Vulnerability

If you discover a security or privacy issue in **POE2 AI Coach** — for example, unintended exposure of local files, character/account data sent to external services, unsafe subprocess argument handling, or path traversal — please report it responsibly:

- Open a private report via **GitHub Security Advisories** (`Security` → `Advisories` → `Report a vulnerability`) on this repository.
- Please **do not** open a public GitHub issue for undisclosed security vulnerabilities.

Include a clear description of the issue, reproduction steps, and the affected version or commit hash if known.

## Security & Privacy Architecture

POE2 AI Coach is designed with the following security guarantees:

- **No game memory inspection or input injection.** The app reads only the configured game client log (`Client.txt` / `KakaoClient.txt`), window bounds/foreground state, and the clipboard once upon explicit hotkey or button activation.
- **No API keys stored.** AI requests execute locally installed, user-authenticated CLI tools (`claude`, `codex`, `agy`) inside an empty temporary working directory with API-key environment variables removed (`ANTHROPIC_API_KEY`, `OPENAI_API_KEY`, etc.) so usage stays on the user's subscription account.
- **Local-only player data.** Character names, account names, local file paths, and raw PoB codes are stripped before constructing AI prompts.
- **Safe `.build` exports.** In-game guide exports only overwrite files authored by POE2 AI Coach and never overwrite user-created `.build` files.
- **Strict Content Security Policy (CSP).** The Tauri WebViews restrict remote image loading exclusively to official GGG CDN (`https://web.poecdn.com`) and `poe2db.tw` icon paths configured in `src-tauri/tauri.conf.json`.
