<div align="center">

# POE2 AI Coach

**Bilingual (English / Korean) desktop companion & click-through in-game overlay for Path of Exile 2.**

<p>
  <strong>English</strong> · <a href="./README.ko.md">한국어</a>
</p>

<p>
  <a href="./LICENSE"><img alt="License: MIT" src="https://img.shields.io/badge/license-MIT-green?style=flat-square" /></a>
  <img alt="Platform: Windows" src="https://img.shields.io/badge/platform-Windows-0078D6?style=flat-square" />
  <img alt="Tauri v2" src="https://img.shields.io/badge/Tauri-v2-24C8DB?style=flat-square" />
  <img alt="React 19" src="https://img.shields.io/badge/React-19-61DAFB?style=flat-square" />
  <img alt="Rust" src="https://img.shields.io/badge/Rust-1.94%2B-DEA584?style=flat-square" />
</p>

</div>

---

**POE2 AI Coach** helps you follow a Path of Exile 2 build guide from Act 1 through Endgame without alt-tabbing. It tracks your game log locally, renders an interactive passive tree roadmap, evaluates items you copy with `Ctrl+Alt+C` using local crafting-odds math plus optional AI analysis, compares upgrades against your equipped gear, and exports native in-game Build Planner (`.build`) files.

> **Fair-Play & Privacy Design**
> - **No memory reading, no screen capture, no automated game input.** The app reads only the game log (`Client.txt` / `KakaoClient.txt`), window bounds, and your clipboard once when you press a hotkey.
> - **No API keys stored & no surprise API billing.** AI features run through your existing signed-in CLI tools (`Claude Code`, `Codex`, or `agy`) in an isolated temp directory with API-key environment variables stripped.
> - **Local-first privacy.** Character names, account info, and raw PoB codes stay on your PC and are never sent to AI.

---

## Features

- **Instant Language Switching (`English` / `Korean`)** — Toggle languages directly from the top bar (with country flag icons) or Settings. Updates the companion UI, in-game overlay, system tray, AI prompts, and generated agent files live. Supports both global English (`Client.txt`) and Korean Kakao (`KakaoClient.txt`) game clients.
- **Multi-Character Management** — Dedicated **Select Character** screen (Card View with official class artwork & side-by-side Compare Table), per-character builds, gear, PoB `.xml` auto-detection & confirmation, chat history, optional automatic switching from the game log with brief overlay notices, and archive/restore controls.
- **Build Guide & In-Game `.build` Export** — Validates AI-researched build plan JSON files (`poe2-coach/build-plan@2`) against bundled GGG passive/gem/mod data, exports them straight to `Documents\My Games\Path of Exile 2\BuildPlanner\`, and opens the build's PoB2 code in Solved Exile with one click.
- **Interactive Passive Roadmap** — Official GGG passive tree canvas with **Compare** (split slider), **Overlay**, **My Tree**, and **Build Tree** views, allocation order badges, **Milestones**, **Skill Gem** unlock track, and live passive allocation tracking from the game log + PoB2 / `.xml` imports.
- **Two-Tier Item Evaluation & Gear Comparison**
  - **Quick Eval** *(local, instant, zero AI cost)*: Highlights `★ Strong Pick` key items and high-tier wanted mods, shows top 3 wanted mods, and checks basic orb crafting (`Orb of Transmutation` / `Orb of Augmentation`).
  - **Detailed Eval** *(local odds + AI)*: Shows every modifier's affix side, rolled tier vs. best possible tier at item level, weighted orb hit chances, removal risk (Chaos/Annulment, only when all affixes are recognized and countable), and AI crafting/swap recommendations.
  - **Auto Gear Comparison**: Automatically diffs candidates against your matching slot in **My Gear**, or press `Ctrl+F2` to compare against any copied item on the open card.
- **My Gear & Resistance Dashboard** — 10-slot paper-doll overview synced via PoB2 build code, watched `.xml` file, or individual evaluated items. Tracks 75% elemental resistance caps, highlights urgent gaps and upgrade priorities, sends optional level/town sync reminders, and caches per-slot AI reviews.
- **Click-Through Overlay & Gem Guide** — Transparent always-on-top overlay (or Windows notifications) for level-ups, upcoming gem milestones (3 levels ahead) with hotkey checklists, Act changes, and repeated-death advice.
- **Ask Coach (AI Chat)** — Context-aware chat grounded in your active build stage, current level/area, today's activity, recent item evaluations, and orb rules, with local chat history and POE2-site-scoped web search.

---

## Default In-Game Hotkeys

Hotkeys are registered **only while Path of Exile 2 is the foreground window** and automatically released when you Alt+Tab. All bindings can be customized in **Settings**.

| Action | Default Key | Behavior |
|---|---|---|
| Evaluate Item | `F2` | Copy an item (`Ctrl+Alt+C`), then press `F2` to evaluate (or close / evaluate a newly copied item) |
| One-Time Detailed AI Eval | `Shift+F2` | Upgrade an open quick-eval card to AI Detailed Eval (or evaluate copied item with AI) |
| Toggle Comparison Reference | `Ctrl+F2` | Copy another item and press `Ctrl+F2` to compare on the open card; press again to return to My Gear |
| Toggle Leveling / Gem Guide | `F3` | Show or hide the current gem & passive milestone guide |
| Select Next Gem | `Shift+F3` | Move cursor through gem goals on the expanded guide (opens guide if closed) |
| Mark Gem Equipped | `Ctrl+F3` | Mark the shown gem as equipped and move to the next (`Shift+F3` right after undoes it) |
| Show / Hide Overlay | `F4` | Hide all overlay cards (keeps a small chip showing missed alert count) |

> **Windows UAC / Admin Note:** If your game launcher runs Path of Exile 2 as Administrator (common with the Kakao launcher), Windows blocks global hotkeys from non-elevated apps. Release builds include an admin manifest, or you can use **Quick Eval from Clipboard** on the **Item Evaluation** tab without elevation.

---

## AI Providers (Optional)

Quick Eval, Passive Roadmap, Build Planner export, and My Gear local verdicts work **100% offline without any AI tool**. For Detailed Eval, Per-Slot AI Review, Repeated-Death Advice, and Ask Coach, install and sign in to one or more of:

1. **Claude Code** (`claude`) — `Claude Opus 5.5`
2. **OpenAI Codex CLI** (`codex`) — `gpt-6.3-astra`
3. **Antigravity CLI** (`agy`) — `Gemini Neon`

In **Auto** mode, the app queries available tools in order (`Claude → Codex → agy`), automatically skipping tools that are not installed, signed out, or out of quota. You can monitor sign-in and quota status (without spending usage) under **Settings → AI Accounts**.

---

## Build Plan Research Workflow & CLI

When the app starts (or when you run `poe2-coach-cli --lang en init`), it writes agent instructions, JSON Schema, and an example plan into `%USERPROFILE%\POE2Coach\`:

- `AGENTS.md` / `CLAUDE.md` — Instructions for AI coding agents to research builds and write valid plans
- `build-plan.schema.json` — Build plan JSON schema (`poe2-coach/build-plan@2`)
- `example-plan.json` — Sample plan
- `builds\` — Drop validated `*.json` build plans here; the app watches this folder live

### CLI Commands (`poe2-coach-cli`)

Use `--lang en` before the command for English messages, agent files and Build Planner exports. To check in-game text and formatting, copy the [English test guide](./AI-Coach-Test.en.build) into `Documents\My Games\Path of Exile 2\BuildPlanner\`.

```bash
poe2-coach-cli [--lang en|ko] validate <file>              # Validate a build plan (exits 1 on errors)
poe2-coach-cli [--lang en|ko] find <name>                  # Look up passive node & gem IDs
poe2-coach-cli [--lang en|ko] find stat <mod text>         # Look up trade stat hashes for wanted_stats
poe2-coach-cli [--lang en|ko] find item <name>             # Look up unique & base names for key_items
poe2-coach-cli [--lang en|ko] export <file> [--dir <dir>]  # Export in-game Build Planner (.build) file
poe2-coach-cli [--lang en|ko] init                         # Regenerate %USERPROFILE%\POE2Coach files
```

---

## Getting Started (Development)

### Prerequisites

- **OS:** Windows 10 / 11 (Win32 foreground window & DPI tracking for the overlay)
- **Node.js:** 20+
- **Rust:** 1.94.1+ (`rustup`)
- **Tauri v2 Windows Build Tools:** Visual Studio C++ Build Tools & WebView2 Runtime

### Install & Run

```bash
# Install frontend dependencies
npm install

# Run the desktop app in development mode (Vite + Tauri)
npm run tauri dev

# Run frontend only (browser preview without Tauri IPC)
npm run dev
```

### Test & Build

```bash
# Type-check & build frontend bundle
npm run build

# Run frontend unit tests (Vitest)
npm test

# Run all Rust tests (coach-core, coach-cli, src-tauri)
cargo test --workspace

# Build release CLI binary and copy to src-tauri/binaries/
npm run cli

# Build full Windows NSIS installer bundle (CLI + Tauri app)
npm run bundle
```

### Refreshing Game Data (New POE2 Patches)

Game data snapshots are bundled locally so the app never scrapes during gameplay. When a new POE2 patch releases, regenerate snapshots with:

```bash
node tools/gen-data.mjs   # Passives, gems, and ascendancies
node tools/gen-mods.mjs   # Item bases, uniques, modifiers, and weights
node tools/gen-tree.mjs   # Passive tree geometry & sprite assets
node tools/gen-icons.mjs  # Item & gem CDN icon mappings
```

---

## Project Structure

```text
poe2-coach/
├── src/                      # React 19 + TypeScript frontend
│   ├── companion/            # Main desktop window (Build, Roadmap, My Gear, Progress, Items, Chat, Settings)
│   ├── overlay/              # Transparent click-through in-game overlay window
│   └── shared/               # Tauri IPC wrappers, i18n, formatting, tree & gear models
├── src-tauri/                # Tauri v2 desktop backend (Win32 overlay, hotkeys, log watcher, AI runner, tray)
├── crates/
│   ├── coach-core/           # Core library (item/log/PoB parsers, mod odds, judge, gear view, prompts, .build export)
│   └── coach-cli/            # CLI validator & exporter for build-research agents
├── public/                   # Bundled passive tree assets & icon tables
├── tools/                    # Patch data refresh & CLI packaging scripts
└── docs/                     # Design specs, localization catalog (docs/i18n/), and architecture notes
```

---

## Data Sources & Attributions

This product isn't affiliated with or endorsed by Grinding Gear Games in any way.

- **Passive Skill Tree Data & Sprite Assets:** [grindinggear/poe2-skilltree-export](https://github.com/grindinggear/poe2-skilltree-export) & GGG CDN (`web.poecdn.com`)
- **Gem, Base Item & Modifier Definitions:** [PathOfBuildingCommunity/PathOfBuilding-PoE2](https://github.com/PathOfBuildingCommunity/PathOfBuilding-PoE2) (MIT)
- **Item / Stat Localization & Icon Tables:** [Kvan7/Exiled-Exchange-2](https://github.com/Kvan7/Exiled-Exchange-2) (MIT)
- **Modifier Crafting Weights:** [poe2db.tw](https://poe2db.tw/us/weightings) community weights (Krakenbul estimates, **CC BY-NC-SA 3.0** — non-commercial personal use only)

---

## Contributing & Security

- Contributions are welcome! See [CONTRIBUTING.md](./CONTRIBUTING.md) for local setup, localization guidelines, and testing expectations.
- For security or privacy reports, see [SECURITY.md](./SECURITY.md).

---

## License

Source code is licensed under the **[MIT License](./LICENSE)**.

Bundled third-party game data snapshots and assets remain subject to their respective licenses — see [THIRD_PARTY_NOTICES.md](./THIRD_PARTY_NOTICES.md) (in particular, `poe2db.tw` modifier weightings in `crates/coach-core/data/mods.json` are licensed under **CC BY-NC-SA 3.0**, non-commercial). Detailed provenance logs are kept in [`crates/coach-core/data/SOURCES.md`](./crates/coach-core/data/SOURCES.md), [`public/tree/SOURCES.md`](./public/tree/SOURCES.md), and [`public/icons/SOURCES.md`](./public/icons/SOURCES.md).
