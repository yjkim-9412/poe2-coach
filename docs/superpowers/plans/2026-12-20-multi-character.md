# 여러 캐릭터 관리 Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** 캐릭터를 여러 개 등록하고, 로그(레벨업·죽음 줄)와 직접 고르기로 바꾸며, 캐릭터마다 빌드·진행·로드맵·장비·기록을 따로 기억한다. 게임 로그와 PoB 파일은 이 컴퓨터의 기본 경로에서 찾아 온다.

**Architecture:**
- 판단은 모두 `coach-core`의 순수 함수로 둔다. 다음을 맡는다.
  - 로그 줄 → 무엇을 할지
  - PoB 파일 고르기
  - 직업 이름 맞추기
- 앱(`src-tauri`)은 캐릭터 등록부 `characters.json`과 캐릭터 폴더 `characters/<id>/`를 읽고 쓴다. 지금 캐릭터의 폴더를 한곳(`AppState::char_dir`)에서 얻는다. 지금 있는 `state.json`·`gear.json`·`history/` 코드는 형식을 바꾸지 않고, 경로만 그 폴더로 바꾼다.
- 화면은 받은 값을 그대로 보여 준다.

**Tech Stack:** Rust 2021 (Tauri 2, serde, regex, roxmltree, dirs, `windows` crate), React 19 + TypeScript (Vite, vitest).

**Spec:** `docs/superpowers/specs/2026-12-20-multi-character-design.md` (2026-12-20 승인, "승인, 계획 쓰기"). 화면은 https://claude.ai/artifact/WpHqXLYB2C1scm7PzFsnhS 를 따른다(캐릭터 선택 화면 · 캐릭터 비교 · 설정 › 캐릭터 · 자동 전환과 알림, 메모). 스펙과 캔버스가 다르면 스펙을 따른다.

## 시작하기 전에

- main에서 새 작업 트리 브랜치로 일한다. main 폴더에서 직접 고치지 않는다.
- 이 계획을 쓸 때(2026-12-20) main 폴더에 다른 작업이 커밋되지 않은 채 있었다. 13개 파일이다.
  - `Tracking::observe`/`follow`, 장비 알림에서 파티원 거르기
  - 평가 레벨 1~100 검사, 게임 위 카드 쌓기
  - 그 작업이 main에 커밋된 뒤에 시작한다. 아직 커밋 안 된 채면 시작하지 말고 사용자에게 묻는다.
  - Task 6은 그 작업의 `Tracking`을 바탕으로 고친다. 그 작업이 버려졌다면 파티원 거르기도 Task 6에서 한다.
  - 계획을 커밋한 직후 그 작업에 한국어 레벨업 줄 고치기도 들어왔다. `log.rs` 패턴, `tests/fixtures/kakao/client-sample.txt`, `tests/log.rs`, `docs/game-checks.md`가 바뀌었다. 그것이 커밋됐으면 Task 1은 빠진 테스트(`parses_korean_level_up_with_mixed_name` 등)만 더하고, 옛 `의 레벨이` 패턴을 남길지는 그 작업을 따른다.
- 매 Task 끝의 검사: `cargo test --workspace`, `cargo clippy --workspace --all-targets`(경고 0), `npx tsc --noEmit`, `npx vitest run`. 화면을 고친 Task는 `npm run build`도 한다.

## Global Constraints

- 캐릭터 이름은 AI 요청에 넣지 않는다. 기존 테스트 `crates/coach-core/tests/prompts.rs` `eval_request_has_no_character_name`은 계속 통과한다.
- 전환 알림은 `Card`로 만들지 않는다. `Card`는 진행 기록과 채팅 맥락(`chat.rs`의 오늘 카드)에 들어가 AI로 갈 수 있기 때문이다. 게임 위 알림은 따로 된 길로 띄운다.
- 캐릭터 폴더 이름은 `c1`, `c2`… 순번이다. 이름을 경로에 쓰지 않는다.
- 읽기만 한다: 게임 로그, PoB가 저장한 `.xml`, 게임 빌드 플래너 폴더. 설치 폴더에서는 `logs\KakaoClient.txt`·`logs\Client.txt`가 있는지만 본다. 게임 파일과 메모리는 읽지 않는다.
- 문서 폴더는 `dirs::document_dir()`로 얻는다. 고정 경로를 쓰지 않는다.
- PoB 빌드 폴더: `<문서>\Path of Building (PoE2)\Builds\`(하위 폴더 포함).
- 자동으로 고른 PoB 파일은 캐릭터마다 처음 한 번 [맞아요]를 누르기 전에는 읽어서 장비·트리에 넣지 않는다.
- 사용자가 직접 고른 값(경로, 동기화 방법, PoB 파일)은 자동 찾기가 덮어쓰지 않는다.
- '로그에서 본 이름'은 최근 20개, 앱을 다시 켜도 남는다. 숨긴 이름은 다시 넣지 않는다.
- 자동 전환 알림: 보조창 줄 10초, 게임 위 알림 4초(버튼 없음), 앱 시작 때는 게임 위 알림 없음.
- 마지막 플레이와 레벨 저장은 1분에 한 번 이하로 쓴다.
- 문구의 조사: 이름 뒤 "로/으로"는 받침에 따라 고른다(ㄹ 받침은 "로"). 헬퍼 `josa_ro(name)`(Rust)·`josaRo(name)`(TS)를 만든다.
- 화면 문구는 한국어이고, 스펙 6장과 캔버스의 문구를 그대로 쓴다.
- 커밋 메시지 끝: `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`. push하지 않는다.

## Review Focus

1. 이름에 한글·숫자·밑줄이 섞인 레벨업 줄(`가나다_12(몽크) 님이 7레벨이 되었습니다.`)과 줄 끝의 `\r`: 이름·직업·레벨을 그대로 읽는다 → Task 1 테스트.
2. 선택 화면이 열려 있는 동안 로그로 캐릭터가 바뀐다: 화면이 새 지금 캐릭터를 보여 주고, 미리보기에서 고르고 있던 카드는 그대로다 → Task 10 테스트(`selectView`).
3. 1분 안에 A→B→A로 두 번 바뀐다: 두 캐릭터의 레벨과 마지막 플레이가 사라지지 않는다(쓰기를 미뤄도 바꿀 때는 바로 쓴다) → Task 6 테스트.
4. 옮기기 때 `history/`가 없거나 `gear.json`만 있는 등 일부 파일만 있다: 있는 것만 옮기고 등록부를 쓴다. 복사 중 실패하면 옛 파일이 그대로다 → Task 5 테스트.
5. 확인한 PoB 파일이 지워지거나 이름이 바뀐다: 동기화 줄이 "파일을 못 찾았어요"를 보이고, 다른 파일을 저절로 연결하지 않는다(새 후보는 다시 "이 파일이 맞나요?"로 묻는다) → Task 8 테스트.

---

## 파일 구조

| 파일 | 맡는 일 |
|---|---|
| `crates/coach-core/src/log.rs` (고침) | 실제 한국어 레벨업 줄, `restore`가 이름별 정보와 마지막 이름 있는 줄의 주인을 돌려줌 |
| `crates/coach-core/src/roster.rs` (새) | 등록부 타입, 로그 줄 → 할 일 판단, 등록·숨김·보관·지우기 |
| `crates/coach-core/src/classes.rs` (새) | 직업·전직의 한국어↔영어 이름표와 맞추기 |
| `crates/coach-core/src/pob_pick.rs` (새) | PoB 빌드 폴더 훑기, 캐릭터에 맞는 파일 고르기 |
| `crates/coach-core/src/text.rs` (새) | `josa_ro` |
| `src-tauri/src/characters.rs` (새) | 캐릭터 폴더, 옮기기, 바꾸기, 캐릭터 명령 |
| `src-tauri/src/paths.rs` (새) | 게임 로그·PoB 폴더 찾기 |
| `src-tauri/src/store.rs`, `commands.rs`, `watch.rs`, `gear.rs`, `chat.rs`, `hotkeys.rs`, `overlay.rs`, `main.rs` (고침) | 지금 캐릭터 폴더 쓰기, 로그 → 등록부 판단, 캐릭터별 채팅·장비 알림, 전환 알림 |
| `src/shared/characters.ts` (새) | 타입, 선택 화면·비교 표의 순수 함수, `josaRo` |
| `src/shared/ClassArt.tsx` (새) | 직업 그림(트리 자료의 `background-<직업>.webp`), 못 불러오면 문양 |
| `src/companion/CharacterSelect.tsx` (새) | 캐릭터 선택 화면(카드로 고르기 / 표로 비교) |
| `src/companion/CharactersSettings.tsx` (새) | 설정 › 캐릭터 |
| `src/companion/App.tsx`, `SettingsTab.tsx`, `gear/*`, `src/overlay/*` (고침) | 상단 버튼, 전환 줄, PoB 확인, 게임 위 알림 |
| `tools/gen-tree.mjs` (고침) | 직업 그림을 같은 고정 커밋에서 받기 |

---

### Task 1: 실제 한국어 레벨업 줄

**Files:**
- Modify: `crates/coach-core/src/log.rs` (`PATTERNS`의 `ko` 레벨업 줄, 머리 주석)
- Create: `crates/coach-core/tests/fixtures/kakao/client-sample.txt`
- Modify: `crates/coach-core/tests/log.rs` (`parses_korean_sample`)
- Modify: `docs/game-checks.md` (레벨업 줄 확인됨, 남은 것: 죽음 줄, 전직 뒤 직업 이름, 파티원 레벨업 줄)

**Interfaces:**
- Produces: `parse_line`이 `[INFO Client N] : 이름(직업) 님이 N레벨이 되었습니다.`를 `LogEvent::LevelUp { character, class, level }`로 읽는다.

- [ ] **Step 1: 테스트 자료와 실패하는 테스트**
  - 자료에는 실제 줄 모양의 레벨업 한 줄(`2026/12/20 14:18:51 410570437 3ef23181 [INFO Client 37420] : TestChar(몽크) 님이 6레벨이 되었습니다.`)을 넣는다.
  - 자료에 실제 지역 이동 줄 하나를 `KakaoClient.txt`에서 이름 없는 줄로 골라 넣는다.
  - 테스트:
    - `parses_korean_level_up`: 위 줄 → `LevelUp { character: "TestChar", class: "몽크", level: 6 }`
    - `parses_korean_level_up_with_mixed_name`: `가나다_12(몽크) 님이 7레벨이 되었습니다.\r` → 이름 `가나다_12`, 직업 `몽크`, 레벨 7
    - `parses_korean_sample`(`#[ignore]` 지움): 레벨업과 지역 이동이 있음. 죽음 확인은 빼고 주석으로 "죽음 줄 확인 뒤 더함"을 남긴다.
- [ ] **Step 2:** `cargo test -p coach-core --test log` → 새 테스트 셋 FAIL
- [ ] **Step 3:** `ko` 레벨업 패턴을 `\] : (?<char>[^\s(]+)\((?<class>[^)]+)\) 님이 (?<level>\d+)레벨이 되었습니다\.?$`로 바꾼다. 옛 패턴은 지운다(실제 줄이 아님). 머리 주석의 출처를 "2026-12-20 KakaoClient.txt에서 확인"으로 고친다.
- [ ] **Step 4:** `cargo test -p coach-core --test log` → PASS
- [ ] **Step 5:** 커밋 `fix: read the Kakao client's real Korean level-up line`

### Task 2: `restore`가 이름별 정보를 돌려준다

**Files:**
- Modify: `crates/coach-core/src/log.rs` (`Restored`, `restore`)
- Test: `crates/coach-core/tests/log.rs`

**Interfaces:**
- Produces:
  - `pub struct SeenName { pub name: String, pub class: Option<String>, pub level: Option<u8> }`, serde camelCase
  - `Restored`에 `pub names: Vec<SeenName>`가 들어간다. 최근 순이고, 이름마다 가장 최근의 직업·레벨이다. `characters_seen`은 지운다. 쓰던 곳은 `names`의 이름으로 바꾼다.
  - `Restored`에 `pub last_named: Option<String>`가 들어간다. 마지막 레벨업·죽음 줄의 주인이다.
  - `character`·`level`·`area_id`는 그대로다.

- [ ] **Step 1: 실패하는 테스트** `restore_lists_each_name_with_its_latest_level`
  - 줄: A 레벨업 10, B 레벨업 3, A 레벨업 11, B 죽음
  - 기대:
    - `names == [B(class 그대로, level 3), A(level 11)]`
    - `last_named == Some("B")`
    - `character == Some("A")`, `level == Some(11)`. 마지막 **레벨업**이기 때문이다.
- [ ] **Step 2:** FAIL 확인 → **Step 3:** 구현 → **Step 4:** PASS(`cargo test -p coach-core --test log`), `cargo build --workspace`로 쓰던 곳이 컴파일되는지 → **Step 5:** 커밋 `feat: restore names each character's latest level`

### Task 3: 캐릭터 등록부와 로그 줄 판단

**Files:**
- Create: `crates/coach-core/src/roster.rs`, `crates/coach-core/src/text.rs`
- Modify: `crates/coach-core/src/lib.rs` (`pub mod roster; pub mod text;`)
- Test: `crates/coach-core/tests/roster.rs`

**Interfaces:**
- Consumes: `LogEvent`, `SeenName`(Task 2)
- Produces:
  - `pub struct CharacterRecord`
    - `id`, `name: Option<String>`. `None`은 "이름 모르는 캐릭터"다.
    - `class: Option<String>`, `level: u8`, `act: Option<ActKey>`, `area_id: Option<String>`
    - `last_played: Option<i64>`, `archived: bool`
    - 마지막 이름 있는 줄 때의 `named_act: Option<ActKey>`, `named_area_id: Option<String>`
  - `pub struct Roster`(serde, `#[serde(default)]`)
    - `current: Option<String>`, `auto_switch: bool`(기본 true), `toast_on_switch: bool`(기본 true)
    - `characters: Vec<CharacterRecord>`, `seen: Vec<SeenRecord>`, `hidden: Vec<String>`
    - `SeenRecord { name, class, level, at: i64 }`
  - `pub enum Decision { Apply, SwitchTo(String /*id*/), UpdateOnly(String), Seen, Ignore }`
  - `pub fn decide(roster: &Roster, event: &LogEvent) -> Decision`. 지역 이동 줄은 언제나 `Apply`다.
  - `impl Roster`
    - `fn by_name(&self, name: &str) -> Option<&CharacterRecord>`
    - `fn register(&mut self, name: &str, class: Option<&str>, level: u8) -> String /*id*/`. 이름 모르는 캐릭터가 있으면 거기에 이름을 붙이고 그 id를 돌려준다. 아니면 다음 순번 id다.
    - `fn note_seen(&mut self, name: &str, class: Option<&str>, level: Option<u8>, at: i64)`. 등록·숨김 이름은 무시하고, 최근 20개만 남긴다.
    - `fn hide(&mut self, name: &str)`, `fn archive(&mut self, id: &str) -> Result<(), &'static str>`(지금 캐릭터면 `Err("지금 하는 캐릭터는 보관할 수 없어요. 다른 캐릭터로 바꾼 뒤 보관해 주세요.")`), `fn unarchive(&mut self, id: &str)`, `fn remove(&mut self, id: &str) -> Result<(), &'static str>`(보관한 캐릭터만)
  - `pub fn josa_ro(name: &str) -> &'static str`(`text.rs`): 받침 없음 또는 ㄹ 받침 → "로", 그 밖 → "으로". 한글이 아닌 끝 글자 → "(으)로".

- [ ] **Step 1: 실패하는 테스트** — 스펙 6.3 표의 칸마다 하나씩 쓴다.
  - `current_character_applies`
  - `other_registered_switches_when_auto` → `SwitchTo(id)`
  - `other_registered_updates_only_when_auto_off`
  - `archived_updates_only`
  - `unregistered_is_seen`
  - `hidden_is_ignored`
  - `area_line_always_applies`
  - `unnamed_current_does_not_take_unregistered_level_ups`: 이름 없는 `c1`이 지금일 때 처음 보는 이름의 레벨업 → `Seen`
  - `first_registration_names_the_unknown_character`: 이름 없는 `c1`이 있을 때 `register("A")` → `"c1"`, 다음 `register("B")` → `"c2"`
  - `seen_keeps_twenty_latest_and_skips_hidden_and_registered`
  - `current_cannot_be_archived`
  - `only_archived_can_be_removed`
  - `josa_ro_follows_the_last_syllable`: 번개몽크→로, 얼음워리어→로, 늑대→로, 칼→로, 검→으로, Abc→(으)로
- [ ] **Step 2:** `cargo test -p coach-core --test roster` → FAIL
- [ ] **Step 3:** 구현
- [ ] **Step 4:** PASS
- [ ] **Step 5:** 커밋 `feat: character roster and log-line decisions`

### Task 4: 직업 이름표와 PoB 파일 고르기

**Files:**
- Create: `crates/coach-core/src/classes.rs`, `crates/coach-core/src/pob_pick.rs`
- Modify: `crates/coach-core/src/pob.rs` (`read_xml`을 `pub`으로), `lib.rs`
- Test: `crates/coach-core/tests/pob_pick.rs` (XML 자료는 `tests/fixtures/pob/`에 짧게)

**Interfaces:**
- Consumes: `pob::read_xml(xml: &str) -> Result<PobBuild, PobError>`, `GameData::ascendancy`
- Produces:
  - `classes.rs`
    - 한국어↔영어 직업·전직 이름표(상수 표). 파일 머리에 출처를 적는다.
    - `pub fn class_matches(log_class: &str, pob_class: &str, pob_ascendancy: Option<&str>, data: &GameData) -> bool`. 대소문자와 공백을 무시한다. 로그 쪽이 전직 이름이면 그 기본 직업으로도 맞춘다.
    - `pub struct ClassArt { pub class: String /* 영어 기본 직업 */, pub index: u8 }`, serde camelCase
    - `pub fn class_art(log_class: &str, pob_ascendancy: Option<&str>, data: &GameData) -> Option<ClassArt>`
      - 전직은 로그의 직업이 전직 이름이면 그것을 쓴다. 아니면 확인된 PoB 파일의 전직을 쓴다.
      - `index`는 기본 직업이 0이다. 전직이면 `ascendancies.json` id 끝의 숫자다(`Monk2` → 2). 트리 자료의 전직 순서와 같다.
      - 직업을 모르면 `None`이다.
  - `pob_pick.rs`
    - `pub struct PobFile { pub path: PathBuf, pub class_name: String, pub ascendancy_name: Option<String>, pub level: Option<u8>, pub saved_at: i64 }`
    - `pub fn scan(dir: &Path) -> Vec<PobFile>`. 하위 폴더까지 `.xml`을 읽고, 못 읽는 파일은 건너뛴다.
    - `pub struct Pick { pub best: Option<PathBuf>, pub similar: usize }`
    - `pub fn pick(files: &[PobFile], class: &str, level: u8, taken: &[PathBuf], data: &GameData) -> Pick`. 스펙 6.6 순서대로 고른다: 직업 맞음 → 연결된 파일 빼기 → 레벨 차이 최소 → 최신 저장. `similar`는 고른 것 말고 직업이 맞는 후보 수다.

- [ ] **Step 1: 실패하는 테스트**
  - `korean_monk_matches_pob_monk`: `class_matches("몽크", "Monk", None)`
  - `ascendancy_in_log_matches_its_base_class`: 이름표의 몽크 전직 하나
  - `warrior_does_not_match_monk`
  - `pick_prefers_closest_level_then_newest`: Monk Lv44(오래됨), Monk Lv90(새것), Monk Lv46(새것), Warrior Lv45 / 캐릭터 몽크 45 → Lv44와 Lv46 중 새것인 Lv46, `similar == 2`
  - `pick_skips_files_taken_by_other_characters`
  - `pick_returns_none_without_a_matching_class`
  - `scan_reads_subfolders_and_skips_broken_files`
  - `class_art_uses_the_ascendancy_id_number`: 로그 `몽크`, PoB 전직 = `Monk2`의 `name` → `ClassArt { class: "Monk", index: 2 }`
  - `class_art_without_ascendancy_is_the_base_picture` → `index: 0`
- [ ] **Step 2:** FAIL → **Step 3:** 구현 → **Step 4:** PASS(`cargo test -p coach-core --test pob_pick`)
- [ ] **Step 5:** 커밋 `feat: class names and picking a character's PoB file`

### Task 5: 캐릭터 폴더와 처음 켤 때 옮기기

**Files:**
- Create: `src-tauri/src/characters.rs` (저장 부분)
- Modify: `src-tauri/src/store.rs`
  - `Settings`의 `character`·`selected_build`를 `#[serde(skip_serializing)]`로 바꾼다. 옮기기에서만 읽는다.
  - `CharacterFile { selected_build: Option<String>, deaths: Vec<DeathMark>, pob: Option<PobLink> }`를 둔다.
  - `DeathMark { level: u8, at: i64 }`: 최근 200개만 남긴다. "이번 구간 죽음"은 고른 빌드의 지금 단계 레벨 범위에 든 것의 수다. 빌드를 바꿔도 다시 셀 수 있다.
  - `PobLink { path: String, confirmed: bool, chosen_by_user: bool }`
- Modify: `src-tauri/src/commands.rs`
  - `AppState`에 `roster: Mutex<Roster>`를 둔다.
  - `pub fn char_dir(&self) -> PathBuf`
  - `selected_plan`/`selected_marks`/`state.json`을 `char_dir` 기준으로 바꾼다.
- Modify: `src-tauri/src/main.rs` (켤 때 옮기기. `settings.log_path` 파일이 있으면 `restore`한 값을 넘기고, 없으면 `None`)
- Test: `src-tauri/src/characters.rs` `#[cfg(test)]` (tempdir)

**Interfaces:**
- Consumes: `Roster`(Task 3), `Restored`(Task 2)
- Produces:
  - `pub fn char_dir(data_dir: &Path, id: &str) -> PathBuf`: `data_dir/characters/<id>`
  - `pub fn load_roster(data_dir) -> Option<Roster>` / `save_roster(data_dir, &Roster) -> io::Result<()>`. 임시 파일에 쓰고 이름을 바꾸는 방식으로, `gear.json`과 같다.
  - `pub fn migrate(data_dir: &Path, legacy: &Settings, restored: Option<&Restored>) -> io::Result<Roster>`. 스펙 6.8을 따른다.
    1. `c1`은 언제나 만든다.
    2. 복사한다.
    3. `characters.json`을 쓴다.
    4. 옛 `state.json`·`gear.json`·`history/`를 지운다.
    - `characters.json`이 있는데 옛 파일이 남았으면 지우기만 한다.
  - `load_character_file(dir)` / `save_character_file(dir, &CharacterFile)`

- [ ] **Step 1: 실패하는 테스트**
  - `migrates_old_layout_into_c1`: `state.json`·`gear.json`·`history/items.jsonl`·`settings.json`(`character: "A"`, `selected_build: "b.json"`) → `characters/c1/` 안에 모두 있고, `c1.name == "A"`, `character.json.selected_build == "b.json"`, 옛 파일 없음
  - `migration_uses_the_logs_last_level_up_when_settings_have_no_name`
  - `migration_without_a_name_makes_an_unnamed_c1`
  - `migration_moves_only_the_files_that_exist` (Review Focus 4)
  - `interrupted_before_roster_is_redone_from_old_files`: 복사 후 `characters.json` 쓰기 전에 멈춘 상태를 만들고 다시 `migrate` → 기록 그대로
  - `leftover_old_files_after_roster_are_removed`
  - `settings_no_longer_write_character_or_build`
- [ ] **Step 2:** `cargo test -p poe2-coach characters` → FAIL
- [ ] **Step 3:** 구현. 진행 기록(`history/events-*`)과 아이템 평가 기록(`items.jsonl`)을 쓰고 읽는 모든 곳은 `state.data_dir` 대신 `state.char_dir()`을 쓴다. `grep -n "data_dir" src-tauri/src`로 하나씩 본다. 설정, AI 계정, 빌드 목록은 `data_dir` 그대로다.
- [ ] **Step 4:** PASS, 전체 검사
- [ ] **Step 5:** 커밋 `feat: per-character folders and moving old records into the first character`

### Task 6: 로그로 바꾸기, 직접 바꾸기, 앱을 켤 때

**Files:**
- Modify: `src-tauri/src/characters.rs`
- Modify: `src-tauri/src/watch.rs` (`run_log`, `handle_event`)
- Modify: `src-tauri/src/commands.rs` (`Tracking`)
- Modify: `src-tauri/src/gear.rs`: 장비 저장소와 `Nudger`를 바꿀 때 다시 읽는다. 알림은 `Decision::Apply`일 때만 센다.
- Modify: `src-tauri/src/chat.rs`: `history: Mutex<HashMap<String /*id*/, Vec<ChatTurn>>>`
- Modify: `src-tauri/src/hotkeys.rs`, `src-tauri/src/gear.rs`: 저장된 AI 리뷰 찾기
- Modify: `crates/coach-core/src/progress.rs`
  - `Progress::switch_character(&mut self, character: Option<String>, level: u8, saved_act: Option<ActKey>)`
    - main 폴더의 커밋 안 된 작업에 같은 이름이 있다. 그것을 넓힌다.
    - `saved_act`가 `None`이면 지금 지역과 막을 그대로 둔다. 로그로 바꾼 경우다.
    - `Some`이면 저장된 막을 쓰고, 다음 지역 이동 줄은 막 바뀜 카드 없이 반영한다. 직접 바꾼 경우다.
    - 지역별 죽은 횟수(메모리)는 비운다.
- Modify: `src/companion/SettingsTab.tsx`, `src/shared/types.ts`, `src/shared/api.ts`
  - 옛 "추적할 캐릭터" 고르기, `set_character` 명령, `ProgressView.characters_seen`을 지운다.
  - 직접 바꾸는 화면은 Task 10에서 생긴다.
- Test: `src-tauri/src/characters.rs` 테스트, `crates/coach-core/tests/progress.rs`

**Interfaces:**
- Consumes: `decide`, `Roster`(Task 3), `char_dir`, `CharacterFile`(Task 5)
- Produces:
  - `pub enum SwitchWhy { Log { level: Option<u8> }, Manual, Startup }`
  - `pub fn switch_to(app: &AppHandle, id: &str, why: SwitchWhy) -> Result<(), String>`
    1. 지금 캐릭터를 저장한다. 레벨, 죽은 횟수, 마지막 플레이를 쓰고, 미뤄 둔 쓰기도 바로 한다.
    2. 로그로 바뀐 경우, 떠나는 캐릭터의 막·지역을 `named_act`/`named_area_id`로 되돌린다.
    3. 새 폴더를 읽는다: 고른 빌드, `state.json`, `gear.json`, 채팅.
    4. 진행을 맞추고 `progress-changed`와 `character-switched`(payload `{ id, from, why }`, `from`은 떠난 캐릭터 id로 [되돌리기]에 쓴다)를 보낸다.
  - 등록부가 바뀌면(본 이름, 레벨, 마지막 플레이, 등록) `characters-changed`를 보낸다.
  - `Decision::Seen`이면 `note_seen`한다. 지금 캐릭터의 죽음 줄은 `CharacterFile.deaths`에 `DeathMark`로 더한다.
  - `pub fn find_saved_review(data_dir: &Path, roster: &Roster, current: &str, key: &str) -> Option<serde_json::Value>`. 지금 캐릭터 폴더를 먼저 보고, 다른 캐릭터 폴더를 본다.
- 앱을 켤 때(스펙 6.4):
  - 로그 쪽 레벨이 더 높으면 고친다.
  - 등록 안 한 이름은 `note_seen`한다.
  - `auto_switch`이고 `last_named`가 등록한 다른 캐릭터(보관 안 함)면 `switch_to(.., Startup)`한다.
  - 그 밖에 캐릭터가 둘 이상이면 `startup-notice` 이벤트를 보낸다.

- [ ] **Step 1: 실패하는 테스트**
  - `log_switch_saves_the_old_character_then_loads_the_new_one`: A의 빌드·체크와 B의 빌드·체크가 섞이지 않는다.
  - `log_switch_rolls_back_the_old_characters_area_to_its_last_named_line`
  - `rapid_switches_keep_both_levels_and_last_played` (Review Focus 3)
  - `party_member_level_up_does_not_nudge_gear`: 등록 안 한 이름의 레벨업은 장비 알림 레벨을 바꾸지 않는다.
  - `chat_history_is_kept_per_character`
  - `saved_review_is_found_in_another_characters_folder`
  - `startup_switches_to_the_last_named_registered_character`
  - `startup_keeps_current_when_last_named_is_unregistered`
  - `log_switch_keeps_the_live_area_and_act`(core)
  - `first_area_after_manual_switch_makes_no_act_card`(core)
  - `switch_notice_never_enters_cards_or_chat_context`: 바꾼 뒤 오늘 카드 목록과 채팅 맥락 글에 이름이 없다.
- [ ] **Step 2:** FAIL → **Step 3:** 구현. 마지막 플레이 쓰기는 1분에 한 번 이하로 미루고, 바꿀 때와 앱을 끌 때는 바로 쓴다.
- [ ] **Step 4:** PASS, 전체 검사
- [ ] **Step 5:** 커밋 `feat: switch characters from the log, by hand and at start`

### Task 7: 게임 로그와 PoB 폴더 자동으로 찾기

**Files:**
- Create: `src-tauri/src/paths.rs`
- Modify: `src-tauri/src/watch.rs` (`find_log`)
- Modify: `src-tauri/Cargo.toml` (`windows` 기능에 `Win32_System_Registry`)

**Interfaces:**
- Produces:
  - `pub struct Roots { pub steam_libraries: Vec<PathBuf>, pub uninstall_locations: Vec<PathBuf>, pub fixed: Vec<PathBuf> }`
    - `fixed`는 `C:\Kakaogames\Path of Exile2`와 `C:\Program Files (x86)\Grinding Gear Games\Path of Exile 2`다.
  - `pub fn roots() -> Roots`
    - 레지스트리 `HKCU\Software\Valve\Steam\SteamPath` → `steamapps\libraryfolders.vdf`의 `"path"` 줄
    - 제거 목록(HKLM·HKCU, WOW6432Node 포함)에서 `DisplayName`에 "Path of Exile 2"가 든 항목의 `InstallLocation`
  - `pub fn log_candidates(r: &Roots) -> Vec<PathBuf>`: 각 설치 폴더(Steam은 `steamapps\common\Path of Exile 2`)의 `logs\KakaoClient.txt`, `logs\Client.txt` 중 있는 것
  - `pub fn newest(paths: &[PathBuf]) -> Option<PathBuf>`: 수정 시각이 가장 최근인 것
  - `pub fn pob_builds_dir() -> Option<PathBuf>`: `dirs::document_dir()/Path of Building (PoE2)/Builds`가 있으면 그것을 쓴다. 단, `Settings.xml`에 빌드 폴더가 적혀 있고 그 폴더가 있으면 그쪽을 쓴다(속성 이름은 PoB 소스 `src/Modules/Main.lua`의 `buildPath` 저장부에서 확인).
  - `pub struct FoundPaths { log: Option<String>, pob_builds: Option<String>, build_planner: Option<String>, builds: Option<String> }`. `None`이 못 찾음이다.
  - 명령: `found_paths() -> FoundPaths`, `refind_log() -> FoundPaths`
- `find_log` 순서:
  1. 저장된 경로가 있고 그 파일이 있으면 그대로 쓴다.
  2. 없으면 게임 창을 본다.
  3. 그래도 없으면 `newest(log_candidates(roots()))`를 쓴다.

- [ ] **Step 1: 실패하는 테스트** (tempdir로 가짜 설치 폴더)
  - `candidates_cover_kakao_steam_and_standalone`
  - `newest_log_wins_among_candidates`
  - `stored_log_path_is_kept_when_it_exists`
  - `libraryfolders_vdf_paths_are_read`(`"path"		"D:\\SteamLibrary"` 줄 두 개)
- [ ] **Step 2:** FAIL → **Step 3:** 구현(레지스트리 읽기는 `cfg(windows)`) → **Step 4:** PASS → **Step 5:** 커밋 `feat: find the game log and the PoB folder on this PC`

### Task 8: 캐릭터의 PoB 파일 — 찾기, 처음 한 번 확인, 장비·트리 가져오기

**Files:**
- Modify: `src-tauri/src/characters.rs`, `src-tauri/src/gear.rs` (`run_watch`, 동기화 줄 상태), `src-tauri/src/commands.rs` (`import_character_tree` 옆에 파일에서 트리 읽기)
- Test: `src-tauri/src/characters.rs` 테스트

**Interfaces:**
- Consumes: `scan`, `pick`(Task 4), `pob_builds_dir`(Task 7), `PobLink`(Task 5), `roadmap::character_tree`. 이 함수는 XML 글도 받는다(`pob::xml_of`).
- Produces:
  - `pub fn auto_link(data_dir, roster, id, data) -> Option<PobProposal>`
    - 연결이 없고 `chosen_by_user`가 아니면 `pick`한 파일을 `PobLink { confirmed: false, chosen_by_user: false }`로 적는다.
  - `PobProposal { path, file_name, class_name, level, saved_at, similar }`
  - 명령:
    - `pob_proposal(id) -> Option<PobProposal>`
    - `confirm_pob_file(id)`: `confirmed = true`. 동기화 방법을 "PoB 파일, 바뀌면 바로"로 하고, 바로 한 번 장비 동기화와 트리 읽기를 한다.
    - `choose_pob_file(id)`: 파일 창으로 고른다. `confirmed = true, chosen_by_user = true`이고 바로 가져온다.
  - 언제 찾나: 앱을 켤 때, `pob_proposal`을 부를 때(내 장비 탭·선택 화면·설정이 열릴 때). 등록할 때는 Task 9의 등록 명령이 `auto_link`를 부른다.
  - 옮겨 온 `gear.json`이 "PoB 파일"이고 `watch_path`가 있으면 `PobLink { confirmed: true, chosen_by_user: true }`로 본다. 기본값 "빌드 코드"는 직접 고른 것으로 보지 않는다.
  - 확인된 파일이 바뀌면 장비 동기화와 내 트리 읽기를 함께 한다. 붙여 넣은 트리와 파일 트리 중 더 최근 것을 쓴다.

- [ ] **Step 1: 실패하는 테스트**
  - `unconfirmed_file_is_never_read_into_gear_or_tree`
  - `confirming_imports_gear_and_tree_once`
  - `user_chosen_file_is_not_replaced_by_auto_link`
  - `migrated_code_method_is_not_a_user_choice`
  - `missing_confirmed_file_shows_not_found_and_links_nothing_else` (Review Focus 5)
  - `newer_paste_wins_over_older_file_tree`
  - `tree_from_xml_file_equals_tree_from_code`: 같은 빌드의 XML 파일과 빌드 코드에서 읽은 `CharacterTree`가 같다.
- [ ] **Step 2:** FAIL → **Step 3:** 구현 → **Step 4:** PASS → **Step 5:** 커밋 `feat: link each character's PoB file after a first confirmation`

### Task 9: 캐릭터 명령과 비교 숫자

**Files:**
- Modify: `src-tauri/src/characters.rs`, `src-tauri/src/main.rs` (명령 등록)
- Modify: `src/shared/api.ts`, `src/shared/types.ts`

**Interfaces:**
- Produces(Tauri 명령, 이름 그대로):
  - `list_characters() -> RosterView { current, auto_switch, toast_on_switch, characters: Vec<CharacterCard>, seen, hidden_count }`
  - `CharacterCard`
    - `id, name, class, art: Option<ClassArt>, level, act, build_title, next_target, last_played, archived`
    - `roadmap: [done, total]`, `gems: [done, total]`, `gear_fit: [fit, total]`
    - `deaths_this_stage`, `gear_method`
  - `switch_character(id)`
  - `register_character(name)`: `seen`에서 직업·레벨을 가져온다.
  - `register_manual(name, class, level)`: '로그에서 본 이름'이 없을 때만 받는다.
  - `hide_name(name)`, `show_hidden_names()`
  - `archive_character(id)`, `unarchive_character(id)`
  - `delete_character(id)`: 화면이 먼저 확인 창을 띄운다.
    - 휴지통으로 보낸다: `windows` 기능 `Win32_UI_Shell`의 `SHFileOperationW`(`FO_DELETE`, `FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_SILENT | FOF_NOERRORUI`).
    - 실패하면 `remove_dir_all`로 지운다.
  - `register_character`는 등록한 뒤 `auto_link`(Task 8)를 부른다.
  - `set_auto_switch(on)`, `set_toast_on_switch(on)`
- 숫자는 각 탭과 같은 함수로 얻는다.
  - 로드맵 찍은 수/전체: 로드맵 탭의 `roadmap(...)` 결과
  - 젬 갖춤/전체: 빌드 가이드의 젬 체크 집계
  - 빌드에 맞는 장비: `gear_view`의 부위 판정이 "쓸 만해요" 이상인 칸 수 / 장비 칸 수
  - 비교 전용 계산을 새로 만들지 않는다.

- [ ] **Step 1: 실패하는 테스트**
  - `card_numbers_match_the_tabs`: 같은 자료로 로드맵 탭의 수와 카드의 `roadmap`이 같다.
  - `register_manual_is_refused_while_seen_names_exist`
  - `delete_is_refused_for_unarchived`
- [ ] **Step 2:** FAIL → **Step 3:** 구현, `types.ts`·`api.ts`에 같은 이름(camelCase)으로 더한다 → **Step 4:** PASS, 전체 검사 → **Step 5:** 커밋 `feat: character commands and comparison numbers`

### Task 10: 캐릭터 선택 화면(카드로 고르기 · 표로 비교)과 직업 그림

**Files:**
- Create: `src/shared/characters.ts`, `src/shared/characters.test.ts`, `src/shared/ClassArt.tsx`, `src/companion/CharacterSelect.tsx`
- Modify: `src/companion/App.tsx`, `src/companion/companion.css`
- Modify: `tools/gen-tree.mjs`
  - 내보내기 자료 `assets/`의 직업 배경 그림(`background-*.webp`)을 같은 커밋에서 `public/tree/`로 받는다. 캔버스 작업이 몽크 그림을 여기서 가져왔다.
  - 영어 기본 직업 → 파일 이름 표를 `public/tree/class-art.json`으로 쓴다. 화면은 파일 이름을 짐작하지 않는다.
  - `SOURCES.md`에 적는다.
- Generate: `public/tree/background-*.webp` (`node tools/gen-tree.mjs`)

**Interfaces:**
- Consumes: `RosterView`, `CharacterCard`, 명령(Task 9)
- Produces (`characters.ts`):
  - `selectView(roster: RosterView, pick: string | null): { cards: CardView[]; preview: CardView | null; startLabel: "이 캐릭터로 시작" | "지금 하는 캐릭터예요"; canStart: boolean }`
    - `pick`이 목록에 없으면 지금 캐릭터를 미리보기로 쓴다.
  - `compareRows(roster: RosterView): { label: string; cells: string[] }[]`. 보관한 캐릭터는 빼고, 행 순서는 스펙 6.7대로다.
  - `josaRo(name: string): "로" | "으로" | "(으)로"`
- 화면:
  - 상단 버튼은 `● 이름 직업 Lv.N (새 이름 N) 캐릭터 선택`이다. 이름 모를 때는 "캐릭터 등록하기"다.
  - 선택 화면은 창 전체를 덮는다. 위쪽 [카드로 고르기 | 표로 비교], [닫기]가 있다.
  - 카드를 누르면 미리보기만 바뀌고, [이 캐릭터로 시작]을 눌러야 바뀐다.
  - 직업 그림(`ClassArt.tsx`)은 `CharacterCard.art`의 `index`번째 원을 쓴다. 작은 자리(64px)에서는 인물 둘레만 잘라 보여 주고, 큰 자리에서는 원 전체를 보여 준다. `art`가 없거나 못 불러오면 문양이다.
- [ ] **Step 1: 실패하는 테스트**(`characters.test.ts`)
  - `selectView keeps the picked card when current changes underneath` (Review Focus 2)
  - `selectView disables start for the current character`
  - `compareRows leaves out archived characters and follows the spec's row order`
  - `josaRo` 표(Task 3과 같은 예)
  - `selectView changes only the preview when a card is picked`
- [ ] **Step 2:** `npx vitest run src/shared/characters.test.ts` → FAIL
- [ ] **Step 3:** 구현. `character-switched` 이벤트에서 `list_characters`를 다시 읽는다.
- [ ] **Step 4:** PASS, `npx tsc --noEmit`, `npm run build`
- [ ] **Step 5:** 앱을 띄워(`npm run tauri dev`) 선택 화면과 비교 표를 눈으로 확인하고, 캔버스와 크게 다른 점을 적는다.
- [ ] **Step 6:** 커밋 `feat: character select screen, comparison and class pictures`

### Task 11: 전환 알림, 설정 › 캐릭터, PoB 확인 줄

**Files:**
- Create: `src/companion/CharactersSettings.tsx`
- Modify: `src/companion/SettingsTab.tsx`: "추적할 캐릭터"를 지우고 "캐릭터" 칸을 넣는다.
- Modify: `src/companion/App.tsx`: 전환 줄, 시작 줄
- Modify: `src/companion/gear/*`: 동기화 줄의 "이 파일이 맞나요?"
- Modify: `src-tauri/src/overlay.rs`, `src/overlay/*`: 게임 위 전환 알림. 4초, 버튼 없음, `Card`가 아닌 따로 된 이벤트 `overlay-notice`로 띄운다.
- Modify: `src/shared/characters.ts`, 테스트

**Interfaces:**
- Consumes: 명령(Task 7·8·9), `character-switched`, `startup-notice` 이벤트(Task 6)
- Produces:
  - `switchLine(name, why, level): string`
    - 로그: `"{이름}{로/으로} 바꿨어요. 로그에 이 캐릭터의 레벨업({level})이 보였어요."`
    - 시작: `"로그를 보니 마지막으로 {이름}{을/를} 했어요. {이름}{로/으로} 바꿨어요."`
  - `startLine(name): string` = `"지난번 캐릭터 {이름}{로/으로} 시작했어요. 다른 캐릭터로 접속했다면 첫 레벨업 때 저절로 바뀌어요."`
  - 게임 위 알림: 제목 `"캐릭터: {이름}"`, 본문 `"F2 평가는 이 캐릭터의 빌드({빌드 제목})로 해요"`
- 화면(캔버스 "설정 › 캐릭터"와 "자동 전환과 알림"):
  - 캐릭터 표: 빌드 고르기, PoB 칸("자동으로 찾음 · 파일 이름 · 바꾸기" / "이 파일이 맞나요? [맞아요] [다른 파일]" / "PoB 파일 없음 · 빌드 코드로 동기화 · 파일 고르기", 후보가 둘 이상이면 "비슷한 파일 N개 · 바꾸기"), 마지막 플레이, [이 캐릭터로], [보관]
  - 전환 줄의 [{떠난 이름}{로/으로} 되돌리기]는 `switch_character(from)`을 부른다.
  - 로그에서 본 이름: [+ 내 캐릭터로 등록], [숨기기], "숨긴 이름 N개 · 다시 보기". 이름이 하나도 없을 때만 [직접 적어서 등록]이 있다.
  - 자동 전환 체크 두 개와 설명 문구(스펙 6.3)
  - 보관한 캐릭터: [되살리기], [기록 지우기](확인 창 "되돌릴 수 없어요")
  - 이 컴퓨터에서 자동으로 찾은 것: 네 줄, 못 찾은 것만 [직접 고르기], 로그에 [다시 찾기]
- [ ] **Step 1: 실패하는 테스트**: `switchLine`·`startLine`의 조사(번개몽크→"로", 검→"으로"), `startLine`은 캐릭터가 둘 이상일 때만 쓰인다(`shouldShowStartLine(roster)`)
- [ ] **Step 2:** FAIL → **Step 3:** 구현 → **Step 4:** PASS, `npx tsc --noEmit`, `npm run build`
- [ ] **Step 5:** 앱에서 설정 › 캐릭터, 전환 줄 10초, 되돌리기를 눈으로 확인
- [ ] **Step 6:** 커밋 `feat: switch notices, character settings and the PoB confirmation`

### Task 12: 게임 확인 목록과 마무리

**Files:**
- Modify: `docs/game-checks.md`

- [ ] **Step 1:** 게임 확인 항목을 더한다.
  - 두 캐릭터를 번갈아 접속해 레벨업 때 바뀌는지
  - 파티 중 파티원 레벨업에 바뀌지 않는지, 파티원의 레벨업 줄이 로그에 남는지
  - 한국어 죽음 줄 문구(한 번 죽고 로그 줄 복사 → `PATTERNS`에 `ko` 죽음 줄, `parses_korean_sample`에 죽음 확인 다시 넣기)
  - 전직 뒤 레벨업 줄의 직업 이름
  - 처음 켤 때 기록 옮기기(설정의 지난 빌드·로드맵 체크·내 장비가 첫 캐릭터에 그대로인지)
  - PoB가 설치된 PC에서 자동으로 찾기와 "이 파일이 맞나요?"
- [ ] **Step 2:** 전체 검사: `cargo test --workspace`, `cargo clippy --workspace --all-targets`(경고 0), `npx tsc --noEmit`, `npx vitest run`, `npm run build`. 결과 숫자를 적는다.
- [ ] **Step 3:** 커밋 `docs: game checks for several characters`
