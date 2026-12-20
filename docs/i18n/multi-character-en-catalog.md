# POE2 AI Coach — Multi-Character English Localization Addendum

This addendum covers all Korean strings introduced in **`feat/multi-character`** (extracted read-only from commit `0afe9e2`, diff against merge-base `232df6b`) that are not yet merged into `main`.

> **Companion JSON resources (ready to merge once `feat/multi-character` lands on `main`):**
> - Frontend: [`locales/multi-character.frontend.en.json`](./locales/multi-character.frontend.en.json)
> - Backend (Rust core + Tauri): [`locales/multi-character.backend.en.json`](./locales/multi-character.backend.en.json)

---

## 1. Frontend String Catalog (`src/`)

### 1.1 Header Character Button & Switch Notice (`src/companion/App.tsx`, `src/shared/characters.ts`)

| Key | Korean (`ko`) | English (`en`) |
|---|---|---|
| `app.characterButton.switchAction` | `캐릭터 선택` | `Switch` |
| `app.characterButton.addCharacter` | `캐릭터 등록하기` | `Add Character` |
| `app.characterButton.newNames` | `새 이름 {count}` | `{count} new` |
| `app.noticeLine.switchNow` | `지금 바꾸기` | `Switch Now` |
| `app.noticeLine.switchBack` | `{name}{josa} 되돌리기` | `Switch back to {name}` |
| `app.noticeLine.switchedStartup` | `로그를 보니 마지막으로 {name}{reul} 했어요. {name}{ro} 바꿨어요.` | `Switched to {name} — most recently played in your game log.` |
| `app.noticeLine.switchedLevelUp` | `{name}{ro} 바꿨어요. 로그에 이 캐릭터의 레벨업({level})이 보였어요.` | `Switched to {name} after seeing a level-up (Lv. {level}) in the game log.` |
| `app.noticeLine.switchedDeath` | `{name}{ro} 바꿨어요. 로그에 이 캐릭터의 죽음이 보였어요.` | `Switched to {name} after seeing a death in the game log.` |
| `app.noticeLine.startedWithLast` | `지난번 캐릭터 {name}{ro} 시작했어요. 다른 캐릭터로 접속했다면 첫 레벨업 때 저절로 바뀌어요.` | `Started with your previous character, {name}. If you log in on another character, Coach will switch automatically on their first level-up.` |
| `chat.characterSwitchedNote` | `캐릭터가 바뀌어서 이 캐릭터와의 대화로 넘어왔어요.` | `Switched to this character's chat history.` |

### 1.2 Character Select & Compare Screen (`src/companion/CharacterSelect.tsx`, `src/shared/characters.ts`)

| Key | Korean (`ko`) | English (`en`) |
|---|---|---|
| `characters.unknownName` | `이름 모르는 캐릭터` | `Unnamed Character` |
| `characters.classUnknown` | `직업 미확인` | `Class Unknown` |
| `characters.level` | `레벨 {level}` | `Lv. {level}` |
| `characters.levelUnknown` | `레벨 미확인` | `Level Unknown` |
| `characters.activeNow` | `지금` | `Active now` |
| `characters.noRecord` | `기록 없음` | `No record` |
| `characters.lastPlayed` | `마지막 플레이 {when}` | `Last played {when}` |
| `characters.activeBadge` | `지금 하는 캐릭터` | `Active Character` |
| `characters.currentlyActive` | `지금 하는 캐릭터예요` | `Currently Active` |
| `characters.startWithThis` | `이 캐릭터로 시작` | `Start with This Character` |
| `characters.switchButton` | `이 캐릭터로` | `Switch` |
| `characters.noBuildSelected` | `고른 빌드 없음` | `No build selected` |
| `characters.metrics.roadmapLabel` | `패시브 로드맵` | `Passive Roadmap` |
| `characters.metrics.roadmapValue` | `{taken} / {total}개 찍음` | `{taken} / {total} allocated` |
| `characters.metrics.gemsLabel` | `스킬 젬` | `Skill Gems` |
| `characters.metrics.gemsValue` | `{have} / {total}개 갖춤` | `{have} / {total} equipped` |
| `characters.metrics.gearFitLabel` | `빌드에 맞는 장비` | `Build-Fit Gear` |
| `characters.metrics.gearFitValue` | `{fit} / {total}칸` | `{fit} / {total} slots` |
| `characters.metrics.noneAria` | `{label} 없음` | `{label}: None` |
| `characters.metrics.progressAria` | `{label} {total}{unit} 중 {current}{unit}` | `{label}: {current} of {total}` |
| `characters.syncMethods.code` | `빌드 코드로 동기화` | `Build Code Sync` |
| `characters.syncMethods.file` | `PoB 파일 지켜보기` | `Watch PoB File` |
| `characters.syncMethods.item` | `아이템 하나씩` | `Save Individual Items` |
| `characters.select.dialogAria` | `캐릭터 선택` | `Select Character` |
| `characters.select.viewGroupAria` | `보기` | `View mode` |
| `characters.select.viewCards` | `카드로 고르기` | `Card View` |
| `characters.select.viewTable` | `표로 비교` | `Compare Table` |
| `characters.select.listAria` | `내 캐릭터` | `My Characters` |
| `characters.select.previewAria` | `고른 캐릭터` | `Selected Character` |
| `characters.select.title` | `캐릭터 선택` | `Select Character` |
| `characters.select.cardsSubtitle` | `고른 캐릭터의 빌드, 로드맵, 장비, 기록으로 바뀌어요.` | `Switch to view that character's build, roadmap, gear, and history.` |
| `characters.select.tableSubtitle` | `등록한 캐릭터를 나란히 봐요. 보관한 캐릭터는 표에 넣지 않아요.` | `Compare your registered characters side by side. Archived characters are excluded.` |
| `characters.select.partyNote` | `파티원 이름일 수 있어서 저절로 등록하지 않아요.` | `Names seen in the log aren't added automatically because they may belong to party members.` |
| `characters.select.manageLink` | `캐릭터 관리` | `Manage Characters` |
| `characters.select.archivedCount` | `보관한 캐릭터 {count}개` | `{count} archived character(s)` |
| `characters.select.archivedHiddenNote` | `보관한 캐릭터 {count}개는 표에서 빠져요.` | `{count} archived character(s) hidden from this table.` |
| `characters.select.seenHeading` | `로그에서 본 이름 · 내 캐릭터면 등록해요` | `Seen in Game Log · Register if it's yours` |
| `characters.select.registerShort` | `+ 등록` | `+ Register` |
| `characters.select.deathsThisStage` | `이번 구간 죽음 {count}번` | `{count} death(s) this stage` |
| `characters.select.selectedBuild` | `고른 빌드` | `Selected Build` |
| `characters.select.nextTarget` | `다음 목표: {target}` | `Next Target: {target}` |
| `characters.select.autoSwitchHint` | `게임에서 이 캐릭터로 레벨업하면 저절로 바뀌기도 해요.` | `Coach can also switch automatically when this character levels up in game.` |
| `characters.select.tableColMetric` | `항목` | `Metric` |
| `characters.select.tableColAction` | `바꾸기` | `Action` |
| `characters.select.rows.classLevel` | `직업·레벨` | `Class & Level` |
| `characters.select.rows.currentAct` | `진행 중인 막` | `Current Act` |
| `characters.select.rows.build` | `고른 빌드` | `Build` |
| `characters.select.rows.nextTarget` | `다음 목표` | `Next Target` |
| `characters.select.rows.deathsThisStage` | `죽은 횟수 (이번 구간)` | `Deaths (This Stage)` |
| `characters.select.rows.gearSync` | `장비 동기화 방법` | `Gear Sync` |
| `characters.select.rows.lastPlayed` | `마지막 플레이` | `Last Played` |
| `characters.select.deathsCount` | `{count}번` | `{count}` |

### 1.3 Settings › Characters (`src/companion/CharactersSettings.tsx`)

| Key | Korean (`ko`) | English (`en`) |
|---|---|---|
| `characters.settings.heading` | `캐릭터` | `Characters` |
| `characters.settings.intro` | `빌드, PoB 파일, 진행 기록은 캐릭터마다 따로 있어요. 이름은 이 컴퓨터 밖으로 나가지 않아요.` | `Builds, PoB files, and progress history are stored separately per character. Character names never leave your PC.` |
| `characters.settings.colCharacter` | `캐릭터` | `Character` |
| `characters.settings.colBuild` | `빌드` | `Build` |
| `characters.settings.colPobFile` | `PoB 파일` | `PoB File` |
| `characters.settings.colLastPlayed` | `마지막 플레이` | `Last Played` |
| `characters.settings.colActions` | `동작` | `Actions` |
| `characters.settings.activeDotAria` | `지금 캐릭터` | `Active character` |
| `characters.settings.buildSelectAria` | `{name}의 빌드` | `Build for {name}` |
| `characters.settings.chooseBuildPlaceholder` | `빌드 고르기` | `Select a build` |
| `characters.settings.archiveButton` | `보관` | `Archive` |
| `characters.settings.archivedNotice` | `{name}{reul} 보관했어요.` | `Archived {name}.` |
| `characters.settings.autoSwitchHeading` | `자동 전환` | `Auto-Switch` |
| `characters.settings.autoSwitchLabel` | `로그에 다른 캐릭터가 보이면 그 캐릭터로 바꾸기` | `Automatically switch when another character appears in the game log` |
| `characters.settings.autoSwitchOverlayLabel` | `자동으로 바뀔 때 게임 위에 알리기` | `Show a brief in-game overlay notice on automatic switch` |
| `characters.settings.autoSwitchNoteOn` | `다른 캐릭터로 접속하면 첫 레벨업이나 죽음 때 바뀌어요. 그 전에는 상단에서 직접 바꿔요.` | `Switches automatically on another character's first level-up or death. Before that, switch manually from the top bar.` |
| `characters.settings.autoSwitchNoteOff` | `상단에서 직접 바꿀 때만 캐릭터가 바뀌어요. 다른 캐릭터의 레벨업 줄은 진행 기록에 쌓지 않아요.` | `Switches only when you pick a character from the top bar. Other characters' level-ups won't be added to your progress.` |
| `characters.settings.archivedHeading` | `보관한 캐릭터` | `Archived Characters` |
| `characters.settings.restoreButton` | `되살리기` | `Restore` |
| `characters.settings.restoredNotice` | `{name}{reul} 되살렸어요.` | `Restored {name}.` |
| `characters.settings.deleteRecordsButton` | `기록 지우기` | `Delete Records` |
| `characters.settings.deleteConfirm` | `{name}의 기록을 지울까요? 되돌릴 수 없어요.` | `Delete all records for {name}? This cannot be undone.` |
| `characters.settings.deletedNotice` | `{name}의 기록을 지웠어요. 폴더는 휴지통에 있어요.` | `Deleted records for {name}. The folder was moved to the Recycle Bin.` |
| `characters.settings.seenHeading` | `로그에서 본 이름` | `Seen in Game Log` |
| `characters.settings.registerButton` | `+ 내 캐릭터로 등록` | `+ Add as My Character` |
| `characters.settings.registeredNotice` | `{name}{reul} 내 캐릭터로 등록했어요.` | `Added {name} as your character.` |
| `characters.settings.hideButton` | `숨기기` | `Hide` |
| `characters.settings.noSeenNames` | `새로 본 이름이 없어요.` | `No new character names seen in the log.` |
| `characters.settings.hiddenCount` | `숨긴 이름 {count}개` | `{count} hidden name(s)` |
| `characters.settings.showHiddenButton` | `다시 보기` | `Show Again` |
| `characters.settings.manualNameLabel` | `이름` | `Name` |
| `characters.settings.manualClassLabel` | `직업` | `Class` |
| `characters.settings.manualLevelLabel` | `레벨` | `Level` |
| `characters.settings.manualSubmitButton` | `직접 적어서 등록` | `Add Manually` |
| `characters.settings.manualAddedNotice` | `{name}{reul} 등록했어요.` | `Added {name}.` |
| `characters.settings.foundHeading` | `이 컴퓨터에서 자동으로 찾은 것` | `Auto-Detected Paths on This PC` |
| `characters.settings.foundLabels.log` | `게임 로그` | `Game Log` |
| `characters.settings.foundLabels.pobBuilds` | `PoB 빌드 폴더` | `PoB Builds Folder` |
| `characters.settings.foundLabels.buildPlanner` | `빌드 플래너` | `Build Planner` |
| `characters.settings.foundLabels.builds` | `에이전트 빌드 폴더` | `Agent Builds Folder` |
| `characters.settings.foundYes` | `찾음` | `Found` |
| `characters.settings.foundNo` | `못 찾음` | `Not Found` |
| `characters.settings.refindButton` | `다시 찾기` | `Re-scan` |
| `characters.settings.browseButton` | `직접 고르기` | `Browse…` |
| `characters.settings.pobBuildsHint` | `캐릭터 줄의 [파일 고르기]로 골라요` | `Use "Choose File" on each character row` |

### 1.4 PoB File Confirmation (`src/companion/PobQuestion.tsx`, `src/shared/characters.ts`)

| Key | Korean (`ko`) | English (`en`) |
|---|---|---|
| `characters.pob.confirmGroupAria` | `PoB 파일 확인` | `Confirm PoB File` |
| `characters.pob.askTitle` | `이 파일이 맞나요?` | `Is this the right PoB file?` |
| `characters.pob.pobClass` | `PoB {className}` | `PoB {className}` |
| `characters.pob.savedAgo` | `{ago} 저장` | `saved {ago}` |
| `characters.pob.similarFiles` | `비슷한 파일 {count}개` | `{count} similar file(s)` |
| `characters.pob.changeLink` | `바꾸기` | `Change` |
| `characters.pob.confirmButton` | `맞아요` | `Yes, Link It` |
| `characters.pob.otherFileButton` | `다른 파일` | `Choose Another` |
| `characters.pob.linkedConfirmed` | `이 파일을 연결했어요.` | `Linked this PoB file.` |
| `characters.pob.linkedChosen` | `고른 파일을 연결했어요 · {name}` | `Linked selected file · {name}` |
| `characters.pob.cellActions.linked` | `바꾸기` | `Change` |
| `characters.pob.cellActions.none` | `파일 고르기` | `Choose File` |
| `characters.pob.cellActions.notFound` | `다른 파일` | `Choose Another` |

---

## 2. Backend String Catalog (`crates/coach-core` & `src-tauri`)

See [`locales/multi-character.backend.en.json`](./locales/multi-character.backend.en.json) for all key/value pairs covering:

- `crates/coach-core/src/gear.rs`: `GearError::Missing` title & hint
- `crates/coach-core/src/roster.rs`: `UNKNOWN`, archive-current error, delete-unarchived error
- `src-tauri/src/characters.rs`: PoB confirmation/linking/missing messages, file dialog title & filter, roster/registration/archive/delete validation messages, and `eprintln!` migration/persistence diagnostics
- `src-tauri/src/commands.rs`: `SWITCHING`, log file picker dialog title & filter, passive tree save error
- `src-tauri/src/overlay.rs`: `switch_notice` title (`Character: {name}`) and body (with/without build)
- `src-tauri/src/switch.rs`: `OLD_LAYOUT_SWITCH`, archived-switch refusal, and `eprintln!` diagnostics
- `src-tauri/src/watch.rs` & `src-tauri/src/gear.rs`: `eprintln!` diagnostics

---

## 3. Non-Translatable Parsers & Integration Notes

### Do NOT Translate (Keep Bilingual / Korean Game-Client Support Intact)
1. **`crates/coach-core/src/classes.rs` (`BASE_CLASSES`, `ASCENDANCIES`)** — Bidirectional KO↔EN tables for all 12 base classes and 27 ascendancies; needed to match Kakao Korean logs to PoB XML files and class artwork.
2. **`crates/coach-core/src/log.rs`** — Korean Kakao level-up pattern (`이름(직업) 님이 N레벨이 되었습니다.`) alongside English patterns.
3. **`src-tauri/src/paths.rs`** — Install folder matching (`pathofexile2` and `패스오브엑자일2`).
4. **`crates/coach-core/src/text.rs` (`josa_ro`) & `src/shared/characters.ts` (`josaRo`, `josaReul`)** — Keep for Korean (`ko`); omit particles in English (`en`) templates.

### Integration Checklist Once `feat/multi-character` Merges Into `main`
1. **Localize class/ascendancy display names (`classes.rs`)**: Add `pub fn localize_class(name: &str, lang: Lang) -> String` using the existing `BASE_CLASSES` / `ASCENDANCIES` tables so a Kakao log's `"몽크"` displays as `"Monk"` in English UI (and `"Monk"` displays as `"몽크"` in Korean UI).
2. **Resolve `"overlay-notice"` event collision**: `main` uses `"overlay-notice"` with `{ ok, title, message, seconds }` for `moved_keys_notice`, whereas `feat/multi-character` emits `"overlay-notice"` with `{ titleKo, bodyKo }` for `switch_notice`. Use a distinct event name (e.g., `"character-switch-notice"`) or unify the payload schema during integration.
3. **Live language switch refresh (`commands.rs::set_language`)**: Emit `"characters-changed"` after activating the new language so `PobLine.text_ko`, class labels, and cached `list_characters` views immediately update in the new language, and clear any active overlay switch notice on `"language-changed"`.
4. **Update `src/shared/i18n.test.tsx` parity**: Merge `multi-character.frontend.en.json` into both `docs/i18n/locales/frontend.en.json` and `src/shared/locales/en.json` (and add matching Korean keys to `src/shared/locales/ko.json`), then extend `crates/coach-core/tests/english.rs` with multi-character regression tests.
