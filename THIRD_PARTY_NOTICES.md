# Third-Party Notices & Data Licenses

This product isn't affiliated with or endorsed by Grinding Gear Games in any way.

While the original source code of **POE2 AI Coach** is licensed under the [MIT License](./LICENSE), this repository bundles generated game data snapshots and third-party assets that remain subject to their respective licenses and terms below.

---

## Bundled Game Data & Assets

### 1. Path of Exile 2 Skill Tree Data & Sprite Assets
- **Source:** [grindinggear/poe2-skilltree-export](https://github.com/grindinggear/poe2-skilltree-export) & Grinding Gear Games CDN (`https://web.poecdn.com`)
- **Files:** `crates/coach-core/data/passives.json`, `crates/coach-core/data/ascendancies.json`, `public/tree/*`
- **Owner / Terms:** Grinding Gear Games. Used strictly for unofficial non-commercial fan-made community tooling. All Path of Exile 2 game assets, names, and trademarks belong to Grinding Gear Games.

### 2. Path of Building Community (PoE2)
- **Source:** [PathOfBuildingCommunity/PathOfBuilding-PoE2](https://github.com/PathOfBuildingCommunity/PathOfBuilding-PoE2)
- **Files:** Gem, base item, and modifier definitions incorporated into `crates/coach-core/data/gems.json`, `crates/coach-core/data/items.json`, and `crates/coach-core/data/mods.json`
- **License:** MIT License

### 3. Exiled Exchange 2
- **Source:** [Kvan7/Exiled-Exchange-2](https://github.com/Kvan7/Exiled-Exchange-2)
- **Files:** Localized item/stat text tables and icon URL mappings incorporated into `crates/coach-core/data/items.json`, `crates/coach-core/data/mods.json`, and `public/icons/icons.json`
- **License:** MIT License

### 4. poe2db.tw Modifier Weightings (Community Estimates)
- **Source:** [poe2db.tw/us/weightings](https://poe2db.tw/us/weightings) (Krakenbul community weighting estimates)
- **Files:** `weights` entries inside `crates/coach-core/data/mods.json`
- **License:** **Creative Commons Attribution-NonCommercial-ShareAlike 3.0 Unported (CC BY-NC-SA 3.0)**
- **Important Notice:** Because this modifier weighting dataset is licensed under **CC BY-NC-SA 3.0**, commercial redistribution of builds or packages that bundle these weights is not permitted under the MIT License alone. If you intend to distribute a commercial derivative of the source code, you must remove or replace the `weights` table in `crates/coach-core/data/mods.json` (the evaluator automatically falls back to uniform modifier counts when weights are absent).

### 5. poe2db.tw Skill Icon Addresses
- **Source:** [poe2db.tw/us/Skill_Gems](https://poe2db.tw/us/Skill_Gems), [poe2db.tw/us/Support_Gems](https://poe2db.tw/us/Support_Gems) and their Korean editions
- **Files:** the `cut` table (gem names and picture addresses) in `public/icons/icons.json`. No picture is bundled; the app loads them from `https://cdn.poe2db.tw` when shown.
- **Owner / Terms:** the pictures are Path of Exile 2 game assets owned by Grinding Gear Games.

### 6. Bundled Web Font
- **Package:** [`@fontsource/noto-sans-kr`](https://github.com/fontsource/font-files) (Google Noto Sans KR)
- **License:** SIL Open Font License 1.1 (OFL-1.1)

---

## Detailed Provenance Logs

Exact upstream commit SHAs, timestamps, and generator commands for each bundled dataset are recorded in:

- [`crates/coach-core/data/SOURCES.md`](./crates/coach-core/data/SOURCES.md)
- [`public/tree/SOURCES.md`](./public/tree/SOURCES.md)
- [`public/icons/SOURCES.md`](./public/icons/SOURCES.md)
