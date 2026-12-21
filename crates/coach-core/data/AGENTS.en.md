# POE2 AI Coach Builds Folder

This folder is read by the POE2 AI Coach app. When the user asks you to research a build guide,
save the result as a **build plan file** in the `builds\` folder using the format below.
Whenever a new file appears here, the app validates it, displays it in the build list, and can export it to the in-game Build Planner.

This file is regenerated every time the app starts. Manual edits will not be preserved.

## Workflow

1. Research the build guide. Verify the source URLs and target game version (patch).
2. Create `builds\<short-english-name>.json` (UTF-8), e.g., `builds\chayula-monk-leveling.json`.
3. Validate the file:
   ```
   "{cli}" --lang en validate builds\<short-english-name>.json
   ```
4. Fix any errors and re-run step 3 until there are zero errors. Fixing warnings is recommended but optional.
5. Once validation passes, report the build name, filename, and sources to the user.
6. If the user asks to export it straight to the game (creates `{FILE_PREFIX}<name>.build` in the game's BuildPlanner folder):
   ```
   "{cli}" --lang en export builds\<short-english-name>.json
   ```

## Rules

- Passive nodes and gems must use **English names or game IDs**. Non-English names will not match.
  Write player-facing text in English. Use `summary`, `title`, `note`, `tips`, `base_types`, `wanted_mods`, `avoid` and `why` as in the example. Omit `name` on passives and gems to use their official English names.
- Look up passive node or gem IDs with:
  ```
  "{cli}" --lang en find "Mystic Stance"
  ```
  Each line prints `ID<TAB>kind<TAB>English name` (up to {FIND_LIMIT} results). If multiple nodes share a name, use the exact ID.
- Put your researched URLs in `sources` and the target game version in `patch`.
- `stages` level ranges must start at level 1 and connect with no gaps or overlaps, e.g., `[1, 30]`, `[31, 60]`, `[61, 100]`.
- List target passive nodes (Notables, Keystones, Ascendancy) in `passives` in **allocation order**.
- Write `slots` criteria for **that progression stage**, not just endgame. Order `wanted_mods` from highest to lowest priority; the app evaluates items against this order.
- Populate `wanted_stats` with trade stat hashes in the **exact same order** as `wanted_mods` (one entry per rank):
  - Find hashes with `find stat <mod text>`, e.g., `find stat maximum Life` → `3299347043`.
  - Matching any hash inside `stats` satisfies that priority rank (e.g., list Fire, Cold, and Lightning Resistance hashes for "Elemental Resistances").
  - If the second column of `find stat` is `prefix+suffix`, you must set `affix` to `"prefix"` or `"suffix"`.
  - The app uses these hashes to check mod tiers for "★ Strong Pick" highlights and calculate orb crafting odds.
- List build-defining uniques or crafting bases in `key_items`. Matching uniques or Normal-rarity bases will immediately trigger "★ Strong Pick".
  - `ref` must be the exact English name. Run `find item <name>` and put the second column (`unique` or `base`) into `kind`.
  - Include a one-line reason, optional 1-based `from_stage`, and optional `min_item_level` for bases.
- In `skills`, `gem` must be a Skill Gem and `supports` must be Support Gems. Swapping them causes a validation error.
- Include the build's **Path of Building 2 build code** in `pob_code`. Users can open this exact code in Solved Exile (https://app.solvedexile.com/poe2) and PoB2, and the app reads full per-stage passive paths from it.
  - Where to get a code: Solved Exile Share → Copy build code, `pobb.in/<id>/raw` (returns the single-line code), or PoB2 Import/Export → Generate.
  - Match each stage's `pob_tree` to the exact tree spec title inside `pob_code`. If the code has only one tree spec, assign `pob_tree` only to the stage it belongs to and leave `pob_tree` unset on other stages.
  - Use a code built on the current patch's passive tree so all nodes resolve cleanly.
  - The code's class and Ascendancy must match `ascendancy`, otherwise validation fails.

## File Format

- `format`: `"{FORMAT}"`
- JSON Schema: `build-plan.schema.json` (in this folder)
- Example: `example-plan.json` (in this folder — format example only, not a real recommended build)

## CLI Tool

- Run each command with `"{cli}" --lang en` to get English messages and export English guides.
- `validate <file>`: exits with code 1 on errors and prints each issue path (e.g., `stages[0].passives[0].node`) with how to fix it.
- `find <name>`: search passive node and gem IDs.
- `find stat <mod text>`: search trade stat hashes and affix sides (`wanted_stats`).
- `find item <name>`: search English names for uniques and bases (`key_items`).
- `export <file> [--dir <dir>]`: generate an in-game Build Planner file (`.build`).
