# POE2 AI 코치 Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Claude Code나 Codex가 조사해 넣은 빌드를 게임 내 가이드(`.build`)로 바꾸고, 게임 로그와 복사한 아이템을 보고 한국어로 코칭하는 개인용 Windows 앱을 만든다.

**Architecture:** 순수 로직은 `coach-core` 라이브러리(테스트 가능, Tauri 없음)에 둔다. 에이전트용 검사 프로그램 `poe2-coach-cli`와 Tauri 2 앱(`src-tauri`)이 이 라이브러리를 같이 쓴다. 화면은 React + TypeScript(Vite)로 만든 창 두 개다: 게임 위 알림 카드(`overlay`)와 코치 창(`companion`). Claude 호출은 앱 쪽에만 있고, 요청 내용은 core의 순수 함수가 만든다.

**Tech Stack:** Rust(1.94.1 이상), Tauri 2, `anthropic` 크레이트(공식 Rust SDK), React 19 + TypeScript + Vite, Vitest, Node 24(데이터 생성 스크립트).

**Spec:** `docs/superpowers/specs/2026-12-19-poe2-ai-coach-design.md` (승인됨, 6.2절은 승인 때 바뀐 빌드 입력 방식). 화면 시안: `docs/mockups/Main.dc.html`(A 코너 알림), `docs/mockups/Companion.dc.html`(C 코치 창).

## Global Constraints

- 저장소 위치: `%USERPROFILE%\projects\poe2-coach`. 이 계획, 설계 문서, `docs/mockups/`, 테스트 파일 `AI-Coach-Test.build`가 이미 들어 있다(2026-12-19).
- Rust 1.94.1 이상(`anthropic` 크레이트 요구). 대상 `x86_64-pc-windows-msvc`, Windows 11만.
- GGG 정책(설계 4.2): 게임 메모리 읽기·게임 파일 수정·게임 입력 보내기·화면 캡처 금지. 클립보드는 단축키를 누를 때 한 번만 읽고, 타이머로 읽지 않는다. 이 범위를 넘는 기능을 더하지 않는다(4.2.1).
- 로그 기본 경로 `C:\Kakaogames\Path of Exile2\logs\KakaoClient.txt`. 게임 실행 파일 `PathOfExile_KG.exe`, `PathOfExile_x64_KG.exe`(해외판 `PathOfExile.exe`, `PathOfExile_x64.exe`도 인정).
- 문서 폴더는 `dirs::document_dir()`(Known Folder)로 찾는다. `Documents`를 코드에 쓰지 않는다. BuildPlanner = `<문서>\My Games\Path of Exile 2\BuildPlanner`.
- `.build`: 파일 이름 앞 `AI코치 - `, `author` = `AI 코치`, UTF-8 BOM 없음, 앱이 만든 파일(`author`가 `AI 코치`)만 덮어쓴다.
- 에이전트 폴더 `%USERPROFILE%\POE2Coach\`: `builds\*.json`, `AGENTS.md`, `CLAUDE.md`, `build-plan.schema.json`, `example-plan.json`. 파일 형식 표시 `"format": "poe2-coach/build-plan@1"`.
- Claude: 모델 `claude-opus-5-5`, 베타 `server-side-fallback-2026-07-01` + `fallbacks: default`, 노력 수준 아이템 평가 `medium` / 사망 조언 `low` / 대화 `medium`, 웹 검색 도구 `web_search_20260318`는 `poe2db.tw`, `poe2wiki.net`, `pathofexile.com`, `poe.kakaogames.com`, `maxroll.gg`, `poe.ninja`로만 제한.
- 인증은 SDK 기본(`Client::from_env()`: `ant auth login` 프로필 또는 `ANTHROPIC_API_KEY`). 앱은 키를 저장하지 않는다. 캐릭터 이름은 Claude에 보내지 않는다.
- 화면 글은 한국어. 글꼴 Noto Sans KR은 앱에 넣는다(인터넷에서 받지 않음).
- 단축키 기본값 F2(아이템 평가/카드 닫기), F3(오버레이 숨기기/보이기). 설정에서 바꿀 수 있다.
- 오버레이 창: 투명, 테두리 없음, 항상 위, 작업 표시줄에 안 나옴, 포커스 안 받음, 마우스 이벤트 무시. 카드는 최대 2장.
- Tauri 앱 식별자 `com.poe2coach.app`. 앱 데이터: `settings.json`, `state.json`, `history/events-YYYY-MM-DD.jsonl`, `history/items.jsonl`.

## Review Focus

1. **아주 큰 로그와 게임 재시작:** `KakaoClient.txt`가 8만 줄 이상이거나 게임이 다시 켜지며 파일이 잘리거나 새로 생긴다. 시작할 때는 파일 끝 4MiB만 읽어 복원하고, 파일이 잘리면 처음부터 다시 따라가야 한다. → Task 6 테스트 `tail_restarts_after_truncation`, `restore_reads_only_the_end`.
2. **에이전트가 쓴 빌드 계획의 흔한 실수:** `node`에 한국어 이름, 이름이 같은 노드 두 개("Avalanche"), BOM, 레벨 구간 빈틈, 보조 젬 자리에 일반 젬. 모두 경로가 붙은 오류 목록으로 나오고, 프로그램이 멈추지 않아야 한다. → Task 2 테스트.
3. **반쯤 쓴 파일:** 에이전트가 쓰는 도중에 앱이 파일을 읽는다. 첫 실패는 0.5초 뒤 다시 읽고, 두 번 연속 실패할 때만 오류를 보여준다. → Task 9 테스트 `reload_waits_for_a_second_failure`.
4. **사용자가 직접 넣은 `.build`:** 이름이 같아도 앱이 만든 파일이 아니면 절대 덮어쓰지 않는다. → Task 4 테스트 `never_overwrites_a_file_the_user_made`.
5. **Claude를 부를 수 없음:** 로그인 안 됨, 네트워크 끊김, 거절, 30초 초과. 카드에 짧은 한국어 오류가 뜨고 앱은 멈추지 않는다. → Task 12 테스트 `refusal_becomes_coach_error`, 그리고 수동 확인 단계.

## 파일 구조

```
poe2-coach/
  Cargo.toml                      워크스페이스: crates/coach-core, crates/coach-cli, src-tauri
  package.json, vite.config.ts    화면(Vite 다중 페이지), Tauri CLI, Vitest
  overlay.html, companion.html
  src/overlay/  src/companion/  src/shared/   화면 코드
  tools/gen-data.mjs              게임 데이터 다시 만들기
  crates/coach-core/
    data/  passives.json gems.json ascendancies.json orbs.json
           build-plan.schema.json example-plan.json SOURCES.md
    src/   lib.rs gamedata.rs plan.rs pob.rs buildfile.rs agents.rs
           log.rs progress.rs item.rs orbs.rs prompts.rs
    tests/ (모듈별 테스트) fixtures/{plans,pob,logs,kakao,items}/
  crates/coach-cli/src/main.rs    poe2-coach-cli: validate, find, export
  src-tauri/src/  main.rs gamewin.rs overlay.rs store.rs watch.rs
                  hotkeys.rs commands.rs claude.rs
```

---

## 1단계: 빌드 넣기와 게임 가이드 (앱 없이도 쓸 수 있음)

### Task 1: 저장소와 게임 데이터

**Files:**
- Create: `Cargo.toml`, `crates/coach-core/Cargo.toml`, `crates/coach-core/src/{lib.rs,gamedata.rs}`, `tools/gen-data.mjs`, `crates/coach-core/data/{passives.json,gems.json,ascendancies.json,SOURCES.md}`, `.gitignore`
- Test: `crates/coach-core/tests/gamedata.rs`

**Interfaces:**
- Produces:
  - `pub struct PassiveNode { pub id: String, pub hash: u32, pub name: String, pub kind: NodeKind, pub ascendancy: Option<String> }`
  - `pub enum NodeKind { Small, Notable, Keystone, Other }` (전직 주요 패시브 = `Notable` + `ascendancy: Some`)
  - `pub struct Gem { pub game_id: String, pub pob_key: String, pub name: String, pub support: bool }`
  - `pub struct Ascendancy { pub id: String, pub name: String, pub class: String }`
  - `impl GameData`: `bundled() -> &'static GameData`, `passive_by_id(&str)`, `passive_by_hash(u32)`, `find_passives(name_or_id) -> Vec<&PassiveNode>`(ID가 맞으면 그 노드, 아니면 주요·핵심 패시브 이름, 대소문자 무시, 완전 일치), `find_gems(name_or_id) -> Vec<&Gem>`(이름·`game_id`·`pob_key`), `ascendancy(id_or_name) -> Option<&Ascendancy>`, `search(query, limit) -> Vec<SearchHit>`(부분 일치, CLI `find`용)
  - `pub struct SearchHit { pub id: String, pub kind: String, pub name: String }`

- [ ] **Step 1: 도구 확인과 저장소 만들기.** `rustc --version`이 1.94.1 이상인지 확인한다(아니면 `rustup update stable`). `%USERPROFILE%\projects\poe2-coach`에서 `git init`을 하고, 이미 있는 `docs/`와 `AI-Coach-Test.build`를 첫 커밋에 넣는다. 워크스페이스 `Cargo.toml`(members 세 개, `resolver = "2"`)과 `coach-core` 라이브러리를 만든다.

- [ ] **Step 2: `tools/gen-data.mjs` 작성.** 입력 두 개를 내려받아 `data/`에 쓴다.
  - 패시브: GitHub `grindinggear/poe2-skilltree-export`의 최신 `data.json`. `nodes`의 키가 PoB 노드 번호(`hash`), 값의 `id`가 문자열 ID다. `kind`: `isKeystone` → keystone, `isNotable` → notable, `isMastery`/`isJewelSocket`/`isAscendancyStart`/`classStartIndex` 있음 → other, 나머지 small. 전직은 `classes[].ascendancies[]`의 `{id, name}` + 직업 이름.
  - 젬: `PathOfBuildingCommunity/PathOfBuilding-PoE2`의 `src/Data/Gems.lua`. 항목마다 키(`pob_key`), `name`, `gameId`(`game_id`), `tags` 안 `support = true`(`support`)만 뽑는다. 정규식으로 충분하다(자동 생성 파일이라 형식이 일정함).
  - `SOURCES.md`에 두 파일의 URL, 커밋 SHA, 생성 날짜를 적는다.
  - 실행: `node tools/gen-data.mjs` → `passives.json`, `gems.json`, `ascendancies.json` 생성.

- [ ] **Step 3: 실패하는 테스트 작성** (`tests/gamedata.rs`). 값은 2026-12-19 데이터 기준이다. 데이터를 새로 만들어 값이 바뀌면 데이터에 맞춰 고친다.

```rust
use coach_core::gamedata::{GameData, NodeKind};

#[test] fn finds_notable_by_name_ignoring_case() {
    let hits = GameData::bundled().find_passives("mystic stance");
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].id, "energy_shield_recovery12");
    assert_eq!(hits[0].kind, NodeKind::Notable);
}
#[test] fn duplicate_notable_names_return_all() {
    assert_eq!(GameData::bundled().find_passives("Avalanche").len(), 2);
}
#[test] fn pob_hash_maps_to_string_id() {
    assert_eq!(GameData::bundled().passive_by_hash(63064).unwrap().id, "energy_shield_recovery12");
}
#[test] fn gem_game_id_can_differ_from_pob_key() {
    let g = GameData::bundled().find_gems("Metadata/Items/Gems/SkillGemCompressedDurationSupport")[0]; // 2026-12-19 정리: gem_by_pob_key 없앰
    assert_eq!(g.game_id, "Metadata/Items/Gems/SupportGemFastForward");
    assert!(g.support);
}
#[test] fn ascendancy_by_name_or_id() {
    let d = GameData::bundled();
    assert_eq!(d.ascendancy("Acolyte of Chayula").unwrap().id, "Monk3");
    assert_eq!(d.ascendancy("monk3").unwrap().name, "Acolyte of Chayula");
}
```

- [ ] **Step 4: 실행해서 실패 확인.** `cargo test -p coach-core --test gamedata` → 컴파일 오류(`gamedata` 없음).
- [ ] **Step 5: `gamedata.rs` 구현.** `include_str!`로 JSON을 넣고 `OnceLock`으로 한 번만 읽는다. 이름 찾기용 소문자 색인을 만든다.
- [ ] **Step 6: 통과 확인.** `cargo test -p coach-core --test gamedata` → 5개 통과.
- [ ] **Step 7: 커밋.** `git add -A && git commit -m "feat(core): bundled passive tree and gem data"`

### Task 2: 빌드 계획 파일 읽기와 검사

**Files:**
- Create: `crates/coach-core/src/plan.rs`, `crates/coach-core/data/example-plan.json`
- Test: `crates/coach-core/tests/plan.rs`

**Interfaces:**
- Consumes: Task 1 `GameData`.
- Produces:
  - 파일 그대로의 타입(serde, 필드 이름은 설계 6.2.1과 같음): `BuildPlan`, `StagePlan { title_ko, levels: [u8; 2], pob_tree: Option<String>, passives: Vec<PassiveTarget>, skills: Vec<SkillPlan>, slots: Vec<SlotPlan>, tips_ko: Vec<String> }`, `PassiveTarget { node, name_ko, note_ko }`, `SkillPlan { gem, supports, from_level: Option<u8>, name_ko, note_ko }`, `SlotPlan { slot: SlotKind, base_types_ko, wanted_mods_ko, avoid_ko, note_ko }`
  - `pub enum SlotKind { Weapon, Offhand, Helmet, Body, Gloves, Boots, Belt, Amulet, Ring1, Ring2 }` (serde 소문자), `fn inventory_id(self) -> &'static str`(설계 6.3 표), `fn label_ko(self) -> &'static str`(무기, 보조 무기, 투구, 갑옷, 장갑, 신발, 허리띠, 목걸이, 반지 1, 반지 2)
  - `pub struct ResolvedPlan { pub plan: BuildPlan, pub ascendancy_id: String, pub stages: Vec<ResolvedStage> }`
  - `pub struct ResolvedStage { pub title_ko: String, pub levels: [u8; 2], pub targets: Vec<ResolvedTarget>, pub tree_nodes: Vec<String>, pub skills: Vec<ResolvedSkill>, pub slots: Vec<SlotPlan>, pub tips_ko: Vec<String> }` (2026-12-19 정리: 단계 제목·장비 기준·팁을 함께 담고 구간은 배열) (`tree_nodes`는 Task 3에서 채움, 그 전엔 비어 있음)
  - `pub struct ResolvedTarget { pub node_id, pub name_en, pub name_ko: Option<String>, pub note_ko: Option<String> }`
  - `pub struct ResolvedSkill { pub game_id, pub name_en, pub name_ko: Option<String>, pub from_level: u8, pub supports: Vec<ResolvedSupport>, pub note_ko: Option<String> }`, `ResolvedSupport { game_id, name_en }`
  - `pub struct Issue { pub path: String, pub message_ko: String, pub candidates: Vec<String> }`, `pub struct Report { pub errors: Vec<Issue>, pub warnings: Vec<Issue> }`
  - `pub fn load_plan(text: &str) -> Result<BuildPlan, Issue>` (BOM 제거, serde 오류는 "N번째 줄 M번째 칸"으로)
  - `pub fn validate(plan: &BuildPlan, data: &GameData) -> (Option<ResolvedPlan>, Report)` (오류가 없을 때만 `Some`)

- [ ] **Step 1: `example-plan.json` 작성.** 차율라 몽크(`Monk3`), 단계 두 개(`[1, 30]`, `[31, 60]`). 1단계 목표 노드 `Mystic Stance` 외 2개, 젬 `Falling Thunder`(보조 젬 1개, `from_level` 1)와 하나 더(`from_level` 8), 슬롯 `weapon`, `body` 포함. `sources`, `name_ko`, `note_ko`를 채운다. 이 파일은 에이전트 예시(Task 5)와 테스트가 같이 쓴다.

- [ ] **Step 2: 실패하는 테스트 작성.** 도우미 `fn with(edit: impl FnOnce(&mut serde_json::Value)) -> Report`는 예시를 고친 뒤 `validate`한 결과를 돌려준다.

```rust
#[test] fn example_plan_is_valid() {
    let (r, rep) = validate(&load_plan(EXAMPLE).unwrap(), GameData::bundled());
    assert!(rep.errors.is_empty(), "{:?}", rep.errors);
    let r = r.unwrap();
    assert_eq!(r.ascendancy_id, "Monk3");
    assert_eq!(r.stages[0].targets[0].node_id, "energy_shield_recovery12");
}
#[test] fn korean_node_name_is_an_error_with_hint() {
    let rep = with(|v| v["stages"][0]["passives"][0]["node"] = "신비한 자세".into());
    assert_eq!(rep.errors[0].path, "stages[0].passives[0].node");
    assert!(rep.errors[0].message_ko.contains("영어"));
}
#[test] fn ambiguous_name_lists_candidates() {
    let rep = with(|v| v["stages"][0]["passives"][0]["node"] = "Avalanche".into());
    assert_eq!(rep.errors[0].candidates.len(), 2);
}
#[test] fn bom_is_accepted() { load_plan(&format!("\u{feff}{EXAMPLE}")).unwrap(); }
#[test] fn syntax_error_reports_line() {
    assert!(load_plan("{\n  \"name\": ,\n}").unwrap_err().message_ko.contains("2번째 줄"));
}
#[test] fn level_gap_is_an_error() {
    let rep = with(|v| v["stages"][1]["levels"] = serde_json::json!([32, 60]));
    assert!(rep.errors.iter().any(|e| e.path == "stages[1].levels"));
}
#[test] fn active_gem_in_support_slot_is_an_error() {
    let rep = with(|v| v["stages"][0]["skills"][0]["supports"] = serde_json::json!(["Falling Thunder"]));
    assert!(rep.errors.iter().any(|e| e.path == "stages[0].skills[0].supports[0]"));
}
#[test] fn stage_without_slots_is_an_error() {
    let rep = with(|v| v["stages"][0]["slots"] = serde_json::json!([]));
    assert!(rep.errors.iter().any(|e| e.path == "stages[0].slots"));
}
#[test] fn missing_sources_is_only_a_warning() {
    let rep = with(|v| v["sources"] = serde_json::json!([]));
    assert!(rep.errors.is_empty());
    assert!(rep.warnings.iter().any(|w| w.path == "sources"));
}
```

- [ ] **Step 3: 실패 확인.** `cargo test -p coach-core --test plan` → 컴파일 오류.
- [ ] **Step 4: `plan.rs` 구현.** 검사 규칙은 설계 6.2.3 그대로다. 레벨 구간: 첫 단계는 1에서 시작하고, 각 단계는 시작 ≤ 끝 ≤ 100이며, 다음 단계는 이전 끝 + 1에서 시작한다. `from_level`이 없으면 단계 시작 레벨이다. 노드는 ID로 먼저 찾고, 없으면 이름으로 찾는다. 하나도 없으면 "영어 이름이나 ID를 쓰세요. `poe2-coach-cli find`로 찾을 수 있어요" 오류를 낸다. 모든 문제를 모아서 돌려준다(첫 오류에서 멈추지 않음).
- [ ] **Step 5: 통과 확인.** `cargo test -p coach-core --test plan` → 9개 통과.
- [ ] **Step 6: 커밋.** `git commit -am "feat(core): build plan loading and validation"` (새 파일은 `git add` 먼저)

### Task 3: PoB 코드 해석 (선택 항목)

**Files:**
- Create: `crates/coach-core/src/pob.rs`, `crates/coach-core/tests/fixtures/pob/{monk.txt,SOURCE.md}`
- Modify: `crates/coach-core/src/plan.rs` (`pob_code` + `pob_tree` 처리)
- Test: `crates/coach-core/tests/pob.rs`

**Interfaces:**
- Consumes: Task 1 `GameData::passive_by_hash`, Task 2 `validate`.
- Produces: `pub struct PobBuild { pub class_name: String, pub ascendancy_name: Option<String>, pub trees: Vec<PobTree> }`, `pub struct PobTree { pub title: String, pub node_hashes: Vec<u32> }`, `pub fn decode(code: &str) -> Result<PobBuild, PobError>`

- [ ] **Step 1: 실패하는 테스트 작성.** `encode_for_test`는 테스트 안에서 `flate2`로 압축하고 URL-safe base64(패딩 없음)로 바꾼다.

```rust
const XML: &str = r#"<PathOfBuilding2><Build className="Monk" ascendClassName="Acolyte of Chayula"/>
<Tree activeSpec="1"><Spec title="Act 1" nodes="63064,44683,70000"/><Spec title="Endgame" nodes="63064"/></Tree></PathOfBuilding2>"#;

#[test] fn decodes_class_and_trees() {
    let b = decode(&format!("  {}\n", encode_for_test(XML))).unwrap();
    assert_eq!(b.class_name, "Monk");
    assert_eq!(b.ascendancy_name.as_deref(), Some("Acolyte of Chayula"));
    assert_eq!(b.trees[0].title, "Act 1");
    assert_eq!(b.trees[0].node_hashes, vec![63064, 44683]); // 65536 이상은 뺌
}
#[test] fn real_monk_code_resolves_every_node() {
    let b = decode(include_str!("fixtures/pob/monk.txt")).unwrap();
    assert!(b.trees.len() >= 2);
    for t in &b.trees { for h in &t.node_hashes { assert!(GameData::bundled().passive_by_hash(*h).is_some(), "{h}"); } }
}
#[test] fn stage_pob_tree_fills_tree_nodes() { /* 예시 계획 + pob_code(XML) + stages[0].pob_tree = "Act 1" */
    assert!(resolved.stages[0].tree_nodes.contains(&"energy_shield_recovery12".to_string()));
}
#[test] fn unknown_pob_tree_title_is_an_error() { /* pob_tree = "없는 제목" → path "stages[0].pob_tree" */ }
#[test] fn pob_ascendancy_mismatch_is_an_error() { /* XML ascendClassName="Invoker", 계획은 Monk3 → path "pob_code" */ }
```

- [ ] **Step 2: `monk.txt` 준비.** pobb.in이나 poe.ninja에서 트리 세트가 2개 이상인 몽크 PoB2 코드 하나를 받아 저장하고, 출처 URL을 `SOURCE.md`에 적는다.
- [ ] **Step 3: 실패 확인.** `cargo test -p coach-core --test pob`
- [ ] **Step 4: 구현.** `base64`(URL-safe, 패딩 허용·미허용 모두) → `flate2` zlib → `roxmltree`. `Build`와 `Spec` 요소는 문서 어디에 있든 찾는다. `Spec`에 제목이 없으면 `"Default"`로 둔다. 노드 번호가 65536 이상(클러스터 가상 노드)이면 뺀다(PoB2 `BuildExportPoE2.lua`와 같은 규칙). `validate`에서 `pob_tree` 노드를 `passive_by_hash`로 문자열 ID로 바꿔 `tree_nodes`를 채운다.
- [ ] **Step 5: 통과 확인.** `cargo test -p coach-core` 전체 통과.
- [ ] **Step 6: 커밋.** `feat(core): optional PoB code for full passive paths`

### Task 4: 게임 가이드 파일 만들기

**Files:**
- Create: `crates/coach-core/src/buildfile.rs`
- Test: `crates/coach-core/tests/buildfile.rs`

**Interfaces:**
- Consumes: Task 2 `ResolvedPlan`.
- Produces:
  - serde 타입(키는 GGG 공식 형식): `BuildFile { name, author, link: Option, description, ascendancy, passives: Vec<BuildPassive>, skills: Vec<BuildSkill>, inventory_slots: Vec<BuildInventorySlot> }`, `BuildPassive { id, level_interval: [u8; 2], additional_text: Option }`, `BuildSkill { id, level_interval, additional_text: Option, support_skills: Vec<BuildSupport> }`, `BuildSupport { id, level_interval }`, `BuildInventorySlot { inventory_id, level_interval, additional_text }`
  - `pub const AUTHOR: &str = "AI 코치"; pub const FILE_PREFIX: &str = "AI코치 - ";`
  - `pub fn to_build_file(plan: &ResolvedPlan) -> BuildFile`, `pub fn to_json(f: &BuildFile) -> String`, `pub fn file_name(plan_name: &str) -> String`
  - `pub fn build_planner_dir() -> Option<PathBuf>`, `pub fn write_build(dir: &Path, f: &BuildFile) -> Result<PathBuf, WriteError>`, `pub enum WriteError { NotOurs(PathBuf), Io(std::io::Error) }`

- [ ] **Step 1: 실패하는 테스트 작성.**

```rust
#[test] fn target_gets_stage_interval_and_note() {
    let f = to_build_file(&resolved_example());
    let p = f.passives.iter().find(|p| p.id == "energy_shield_recovery12").unwrap();
    assert_eq!(p.level_interval, [1, 30]);
    assert!(p.additional_text.as_deref().unwrap().contains("목표 1/3"));
}
#[test] fn node_in_two_stages_gets_one_merged_interval() { /* 같은 노드를 2단계 목표에도 넣음 */
    assert_eq!(f.passives.iter().filter(|p| p.id == "energy_shield_recovery12").count(), 1);
    assert_eq!(p.level_interval, [1, 60]);
}
#[test] fn skill_interval_starts_at_from_level() { /* from_level 8인 젬 → [8, 30] */ }
#[test] fn one_slot_entry_per_stage() {
    assert!(f.inventory_slots.iter().any(|s| s.inventory_id == "BodyArmour1" && s.level_interval == [1, 30]));
}
#[test] fn braces_are_removed_from_text() { /* note_ko = "a{b}c" → "abc" */ }
#[test] fn json_has_no_bom_and_game_keys() {
    let s = to_json(&f); assert!(!s.starts_with('\u{feff}')); assert!(s.contains("\"inventory_slots\""));
}
#[test] fn never_overwrites_a_file_the_user_made() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join(file_name(&f.name)), r#"{"name":"x","author":"me"}"#).unwrap();
    assert!(matches!(write_build(dir.path(), &f), Err(WriteError::NotOurs(_))));
}
#[test] fn overwrites_our_own_file() { /* 두 번 쓰기 → 두 번째도 Ok */ }
```

- [ ] **Step 2: 실패 확인.** `cargo test -p coach-core --test buildfile`
- [ ] **Step 3: 구현.** 규칙은 설계 6.3. 정해진 문구(테스트가 확인하는 형식):
  - 목표 노드: `<m>{<gold>{<단계 제목> 목표 k/n}}` + (`note_ko`가 있으면) `\n` + `note_ko`
  - 젬: `<gold>{N레벨부터}` + (`note_ko`가 있으면) `\n` + `note_ko`
  - 장비 칸: 첫 줄 `<m>{<gold>{<단계 제목> · <슬롯 한국어>}}`, 다음 `<grey>{베이스: a, b}`, 원하는 옵션 `1. …` 번호 목록, 피할 것이 있으면 `<red>{피할 것: …}`, 마지막에 `note_ko`
  - `description` = `summary_ko` + `\n조사: <researched_by> · 기준 패치 <patch>`, `link` = 첫 출처
  - `pob_tree`가 있는 단계는 `tree_nodes` 전체를 넣고, 목표 노드에만 글을 단다.
  - 쓰기: 같은 이름의 파일이 있고 `author`가 `AI 코치`가 아니면(또는 JSON이 아니면) `NotOurs`. 임시 파일에 쓴 뒤 이름을 바꾼다(게임 파일 감시가 반쯤 쓴 파일을 읽지 않게).
- [ ] **Step 4: 통과 확인.** `cargo test -p coach-core --test buildfile` → 8개 통과.
- [ ] **Step 5: 커밋.** `feat(core): write GGG .build guide files`

### Task 5: 에이전트 안내와 검사 프로그램

**Files:**
- Create: `crates/coach-core/src/agents.rs`, `crates/coach-core/data/build-plan.schema.json`, `crates/coach-cli/{Cargo.toml,src/main.rs}`
- Test: `crates/coach-core/tests/agents.rs`, `crates/coach-cli/tests/cli.rs`

**Interfaces:**
- Consumes: Task 2 `load_plan`/`validate`, Task 4 `to_build_file`/`write_build`/`build_planner_dir`, Task 1 `search`.
- Produces:
  - `pub fn agents_md(cli_path: &Path) -> String`, `pub const CLAUDE_MD: &str`(한 줄: "이 폴더의 AGENTS.md를 따르세요"), `pub const PLAN_SCHEMA: &str`, `pub const EXAMPLE_PLAN: &str`
  - `pub fn agent_dir() -> Option<PathBuf>` (= `%USERPROFILE%\POE2Coach`), `pub fn write_agent_files(dir: &Path, cli_path: &Path) -> io::Result<()>` (`builds\` 폴더도 만듦)
  - 보고서 글: `impl Display for plan::Report` (한국어. 오류가 없으면 "문제 없음"으로 시작). 파일 글을 읽고 검사까지 하는 `plan::check(text, data) -> (Option<ResolvedPlan>, Report)`(읽기 오류도 보고서 오류로 담음)는 앱도 그대로 쓴다.
  - 명령줄: `poe2-coach-cli validate <file>`(오류가 있으면 종료 코드 1), `poe2-coach-cli find <query>`(줄마다 `id<TAB>kind<TAB>name`, 최대 20개), `poe2-coach-cli export <file> [--dir <dir>]`(기본 BuildPlanner 폴더), `poe2-coach-cli init`(`write_agent_files`를 자기 경로로 실행)

- [ ] **Step 1: 실패하는 테스트 작성.**

```rust
// tests/agents.rs
#[test] fn agents_md_names_cli_path_and_format() {
    let s = agents_md(Path::new(r"C:\x\poe2-coach-cli.exe"));
    for k in [r"C:\x\poe2-coach-cli.exe", "poe2-coach/build-plan@1", "validate", "find", "example-plan.json"] { assert!(s.contains(k), "{k}"); }
}
#[test] fn example_plan_matches_schema() {
    let schema: serde_json::Value = serde_json::from_str(PLAN_SCHEMA).unwrap();
    let v = jsonschema::validator_for(&schema).unwrap();
    assert!(v.is_valid(&serde_json::from_str(EXAMPLE_PLAN).unwrap()));
}
// coach-cli/tests/cli.rs (assert_cmd)
#[test] fn validate_ok_exits_zero() { cli().args(["validate", EXAMPLE_PATH]).assert().success().stdout(contains("문제 없음")); }
#[test] fn validate_bad_exits_one_with_path() { /* node를 한국어로 바꾼 임시 파일 */ .failure().code(1).stdout(contains("stages[0].passives[0].node")); }
#[test] fn find_prints_ids() { cli().args(["find", "mystic stance"]).assert().success().stdout(contains("energy_shield_recovery12")); }
#[test] fn export_writes_prefixed_file() { /* --dir 임시 폴더 → "AI코치 - <이름>.build" 존재 */ }
```

- [ ] **Step 2: 실패 확인.** `cargo test -p coach-core --test agents && cargo test -p coach-cli`
- [ ] **Step 3: 구현.** `AGENTS.md`에 들어갈 절(한국어):
  1. 이 폴더가 무엇인지(POE2 AI 코치가 읽는 빌드 폴더)
  2. 작업 순서: 공략 조사 → `builds\<짧은-영문-이름>.json` 작성 → `validate` → 오류 고치기 → 통과하면 사용자에게 빌드 이름과 출처를 알림
  3. 규칙: 노드와 젬은 영어 이름이나 ID로 쓴다. `name_ko`는 화면 표시용이다. 출처 URL을 적는다. 기준 패치를 확인한다. 레벨 구간은 1부터 빈틈 없이 잇는다. `slots`는 현재 단계 기준으로 한국어로 쓴다. 목표 노드는 찍을 순서대로 적는다.
  4. 파일 형식: 스키마와 `example-plan.json` 경로
  5. `find` 사용법과 검사 프로그램 전체 경로

  스키마는 설계 6.2.1을 JSON Schema(draft 2020-12)로 옮긴 것이다.
- [ ] **Step 4: 통과 확인.** 위 두 명령 통과.
- [ ] **Step 5: 1단계 수동 확인(사용자와 함께).** `cargo build --release -p coach-cli` 후 `poe2-coach-cli init`으로 `POE2Coach` 폴더를 만든다(앱이 생긴 뒤에는 앱이 켤 때마다 다시 쓴다). 사용자가 Codex나 Claude Code에게 "POE2Coach 폴더 안내를 읽고 차율라 몽크 레벨링 빌드를 조사해서 넣어줘"라고 시킨다. 에이전트가 `validate`를 통과시키면 `export`로 게임 폴더에 쓰고, 게임 Build Planner에서 보이는지 확인한다(게임 설치 후).
- [ ] **Step 6: 커밋.** `feat(cli): agent guide files and poe2-coach-cli`

---

## 게임 확인 (Task G, 사용자와 함께, Task 6·11 전에)

게임 설치가 끝나면 한다. Task 1~5와 순서는 상관없다. 결과는 설계 4.3절의 각 항목에 적고, 샘플은 저장소에 넣는다.

### Task G: 게임 확인과 샘플 모으기

**Files:**
- Create: `crates/coach-core/tests/fixtures/kakao/client-sample.txt`, `crates/coach-core/tests/fixtures/items/*.txt`, `docs/game-checks.md`

- [ ] **Step 1:** 게임을 "창 모드 전체 화면(테두리 없음)"으로 켠다. Build Planner에 `[테스트] AI 코치 연동 확인 - 차율라 몽크`가 보이는지, 게임을 다시 켜야 보이는지 기록한다(4.3 #1).
- [ ] **Step 2:** 지역을 두 번 옮기고, 레벨을 한 번 올리고, 한 번 죽는다. `KakaoClient.txt` 끝 300줄을 `client-sample.txt`로 저장한다. 캐릭터 이름은 `TestChar`로 바꾼다(4.3 #2). 파티 플레이 줄이 있으면 같이 넣는다.
- [ ] **Step 3:** 아이템 6개(일반·마법·희귀 × 무기·방어구·장신구)마다 Ctrl+C 결과를 `<등급>-<종류>-basic.txt`로, Ctrl+Alt+C 결과를 `<등급>-<종류>-advanced.txt`로 저장한다. 타락 아이템과 두 줄짜리 옵션(하이브리드)이 있는 아이템을 하나씩 더 모은다(4.3 #3). 사용자가 복사한 텍스트를 대화창에 붙여 넣으면 Claude가 파일로 저장한다.
- [ ] **Step 4:** 게임 옵션에서 F2, F3에 기본 동작이 묶여 있는지 확인한다(4.3 #5). 겹치면 Global Constraints의 기본값을 바꾼다.
- [ ] **Step 5:** `docs/game-checks.md`에 결과를 적고 커밋한다. `docs: game check results and samples`

---

## 2단계: 진행 추적과 알림 카드

### Task 6: 로그 해석과 따라가기

**Files:**
- Create: `crates/coach-core/src/log.rs`, `crates/coach-core/tests/fixtures/logs/en-sample.txt`
- Test: `crates/coach-core/tests/log.rs`

**Interfaces:**
- Produces:
  - `pub enum LogEvent { AreaEntered { level: u8, area_id: String }, LevelUp { character: String, class: String, level: u8 }, Death { character: String } }`
  - `pub fn parse_line(line: &str) -> Option<LogEvent>`
  - `pub struct LogTail`, `LogTail::open_at_end(path) -> io::Result<Self>`, `fn poll(&mut self) -> io::Result<Vec<String>>` (새로 완성된 줄만)
  - `pub struct Restored { pub character: Option<String>, pub level: Option<u8>, pub area_id: Option<String>, pub characters_seen: Vec<String> }`, `pub fn restore(path: &Path, max_bytes: u64) -> io::Result<Restored>`
  - `pub const RESTORE_BYTES: u64 = 4 * 1024 * 1024;`

- [ ] **Step 1: 실패하는 테스트 작성.** 영어 형식 줄(해외판, poe2overlay 기준)과 Task G의 한국어 샘플을 둘 다 쓴다.

```rust
#[test] fn parses_area_line() {
    assert_eq!(parse_line(r#"2026/12/19 20:01:02 1 a [INFO Client 1] Generating level 12 area "G1_4" with seed 3"#),
        Some(LogEvent::AreaEntered { level: 12, area_id: "G1_4".into() }));
}
#[test] fn parses_english_level_up_and_death() {
    assert!(matches!(parse_line("... [INFO Client 1] : TestChar (Monk) is now level 7"), Some(LogEvent::LevelUp { level: 7, .. })));
    assert!(matches!(parse_line("... [INFO Client 1] : TestChar has been slain."), Some(LogEvent::Death { .. })));
}
#[test] fn parses_korean_sample() {
    let evs: Vec<_> = include_str!("fixtures/kakao/client-sample.txt").lines().filter_map(parse_line).collect();
    assert!(evs.iter().any(|e| matches!(e, LogEvent::LevelUp { .. })));
    assert!(evs.iter().any(|e| matches!(e, LogEvent::Death { .. })));
    assert!(evs.iter().any(|e| matches!(e, LogEvent::AreaEntered { .. })));
}
#[test] fn tail_returns_only_complete_new_lines() {
    // 파일 "old\n" → open_at_end → poll()==[]; "x\ny" 추가 → ["x"]; "\n" 추가 → ["y"]
}
#[test] fn tail_restarts_after_truncation() {
    // 100바이트 → open_at_end → 파일을 "new line\n"으로 다시 씀 → poll()==["new line"]
}
#[test] fn restore_reads_only_the_end() {
    // 5MB 채움 줄 + 끝에 area G2_1, "TestChar (Monk) is now level 23" → restore(p, 1024)
    // → level Some(23), area Some("G2_1"), character Some("TestChar")
}
```

- [ ] **Step 2: 실패 확인.** `cargo test -p coach-core --test log`
- [ ] **Step 3: 구현.** 패턴은 `(언어, 종류, 정규식)` 표 하나에 모은다. 한국어 줄은 Task G 샘플에서 정한다. 샘플에 레벨업·사망 줄이 없으면 그 테스트를 지우고 설계 4.3 #2의 대안(카드 빼기, 레벨 직접 입력)을 `docs/game-checks.md`에 적는다. `File::open`은 Windows에서 기본적으로 읽기·쓰기·삭제 공유 모드로 열리니 그대로 쓴다. 파일 길이가 현재 위치보다 짧아지면 위치를 0으로 돌린다. `restore`는 끝 `max_bytes`만 읽고 뒤에서부터 훑는다.
- [ ] **Step 4: 통과 확인.** `cargo test -p coach-core --test log` → 6개 통과.
- [ ] **Step 5: 커밋.** `feat(core): KakaoClient.txt parsing and tailing`

### Task 7: 진행 상태와 카드 판단

**Files:**
- Create: `crates/coach-core/src/progress.rs`
- Test: `crates/coach-core/tests/progress.rs`

**Interfaces:**
- Consumes: Task 2 `ResolvedPlan`, Task 6 `LogEvent`.
- Produces:
  - `pub enum ActKey { Act(u8), Interlude(u8), Endgame }` (serde `rename_all = "camelCase"` → `{"act":2}`), `pub fn act_of(area_id: &str) -> Option<ActKey>`
  - `pub struct Marks { pub targets_done: HashSet<String>, pub gems_done: HashSet<String> }`
  - `pub enum Card { LevelUp { level: u8, next_target: Option<ResolvedTarget>, gems: Vec<ResolvedSkill> }, ActChanged { act: ActKey, stage_title: Option<String>, tips: Vec<String> }, RepeatedDeath { area_id: String, count: u32 } }` (serde `tag = "kind", rename_all = "camelCase", rename_all_fields = "camelCase"` → `{"kind":"levelUp","nextTarget":…}`)
  - `pub struct Progress { pub character: Option<String>, pub level: u8, pub area_id: Option<String>, pub act: Option<ActKey>, .. }`, `Progress::from_restored(&Restored, chosen_character: Option<&str>)`, `fn apply(&mut self, ev: &LogEvent, plan: Option<&ResolvedPlan>, marks: &Marks) -> Vec<Card>`
  - `pub fn current_stage(plan: &ResolvedPlan, level: u8) -> Option<usize>`, `pub fn next_target<'a>(plan: &'a ResolvedPlan, level: u8, marks: &Marks) -> Option<&'a ResolvedTarget>`

- [ ] **Step 1: 실패하는 테스트 작성.**

```rust
#[test] fn next_target_follows_level_share() {
    // 단계 [1,30], 목표 3개, 레벨 11 → floor((11-1)*3/30) = 1 → targets[1]
}
#[test] fn marked_target_is_skipped() { /* targets[1] 완료 표시 → targets[2] */ }
#[test] fn level_up_card_lists_gems_planned_at_that_level() { /* from_level 8 젬 → 레벨 8 카드에 포함, 9에는 없음 */ }
#[test] fn act_card_only_when_act_changes() { /* G1_1→G1_2: 없음, →G2_1: ActChanged(Act(2)) */ }
#[test] fn third_death_in_same_area_triggers_once() { /* 사망 1,2: 없음 / 3: RepeatedDeath{count:3} / 4: 없음 */ }
#[test] fn other_characters_are_ignored() { /* character "TestChar"일 때 LevelUp{character:"Friend"} → 카드 없음, 레벨 그대로 */ }
#[test] fn act_of_area_ids() {
    assert_eq!(act_of("G1_town"), Some(ActKey::Act(1)));
    assert_eq!(act_of("P2_1"), Some(ActKey::Interlude(2)));
    assert_eq!(act_of("MapForest"), Some(ActKey::Endgame));
    assert_eq!(act_of("HideoutFelled"), None);
}
```

- [ ] **Step 2: 실패 확인.** `cargo test -p coach-core --test progress`
- [ ] **Step 3: 구현.** `next_target`: 레벨이 속한 단계의 목표 `n`개 중 `floor((level - start) * n / (end - start + 1))`번째부터 보고, 완료 표시된 것을 건너뛴 첫 목표를 고른다. 막 판단: `^G(\d+)_` → Act, `^P(\d+)_` → Interlude, `^Map` → Endgame, 나머지(마을·은신처 등)는 막을 바꾸지 않는다. Task G 샘플의 지역 ID가 이 규칙과 다르면 표를 고치고 테스트에 그 ID를 넣는다. 캐릭터가 정해지지 않았으면 처음 나온 레벨업 캐릭터로 정한다. 사망 수는 지역 ID별로 세고, 앱을 다시 켜면 초기화한다.
- [ ] **Step 4: 통과 확인.** → 7개 통과.
- [ ] **Step 5: 커밋.** `feat(core): progress tracking and card triggers`

### Task 8: 앱 뼈대 (창, 트레이, 게임 창 따라가기)

**Files:**
- Create: `package.json`, `vite.config.ts`, `tsconfig.json`, `overlay.html`, `companion.html`, `src/overlay/main.tsx`, `src/companion/main.tsx`, `src-tauri/{Cargo.toml,build.rs,tauri.conf.json,capabilities/default.json,icons/}`, `src-tauri/src/{main.rs,gamewin.rs,overlay.rs}`
- Test: `src-tauri/src/overlay.rs` 안 단위 테스트

**Interfaces:**
- Produces:
  - `pub enum Corner { TopRight, MiddleRight, TopLeft }` (serde `snake_case`)
  - `pub struct Rect { pub x: i32, pub y: i32, pub w: i32, pub h: i32 }`, `pub fn overlay_rect(game: Rect, corner: Corner, scale: f64) -> Rect` (카드 열 360×520 논리 픽셀, 게임 창 안쪽 16 논리 픽셀 여백)
  - `pub struct GameWindow { pub hwnd: isize, pub rect: Rect, pub exe_path: PathBuf }`, `pub fn find_game_window() -> Option<GameWindow>`, `pub fn is_foreground(hwnd: isize) -> bool`
  - Tauri 이벤트 `overlay-visible`(bool)

- [ ] **Step 1: 뼈대 만들기.** Vite React TS(다중 페이지: `overlay.html`, `companion.html`)와 `@tauri-apps/cli`를 저장소 루트에 둔다. `tauri.conf.json`에 창 두 개를 정의한다. `overlay`는 Global Constraints의 오버레이 설정에 `visible: false`를 더한다. `companion`은 일반 창 1100×760이다. 트레이 메뉴는 "코치 창 열기", "오버레이 보이기/숨기기", "종료" 세 가지다. 플러그인: `tauri-plugin-global-shortcut`, `tauri-plugin-single-instance`.
- [ ] **Step 2: 실패하는 테스트 작성** (`overlay.rs` 안).

```rust
#[test] fn top_right_sits_inside_game_with_margin() {
    let r = overlay_rect(Rect { x: 0, y: 0, w: 1920, h: 1080 }, Corner::TopRight, 1.0);
    assert_eq!((r.x, r.y, r.w, r.h), (1920 - 16 - 360, 16, 360, 520));
}
#[test] fn scale_150_uses_physical_pixels() {
    let r = overlay_rect(Rect { x: 100, y: 50, w: 2560, h: 1440 }, Corner::TopLeft, 1.5);
    assert_eq!((r.x, r.y, r.w, r.h), (100 + 24, 50 + 24, 540, 780));
}
#[test] fn middle_right_is_vertically_centered() { /* y = game.y + (h - 520*scale)/2 */ }
```

- [ ] **Step 3: 실패 확인.** `cargo test -p poe2-coach overlay`
- [ ] **Step 4: 구현.** `overlay_rect`를 구현한다. `gamewin.rs`는 `windows` 크레이트로 `EnumWindows` → 창 프로세스의 실행 파일 이름(`QueryFullProcessImageNameW`)이 게임 실행 파일인 창을 찾는다. 게임 메모리는 읽지 않는다. 500ms마다 게임 창을 찾아 오버레이 위치를 맞추고, 게임 창이 맨 앞일 때만 보이게 한다. 오버레이를 만든 직후 `set_ignore_cursor_events(true)`를 부른다. F3은 오버레이를 사용자가 숨긴 상태로 바꾼다.
- [ ] **Step 5: 통과 확인.** `cargo test -p poe2-coach` 통과.
- [ ] **Step 6: 수동 확인.** `npm run tauri dev`. 게임(테두리 없는 창 모드)을 켜고 다음을 확인한다. 하나라도 안 되면 `docs/game-checks.md`에 적고 설계 4.3 #4의 대안(Windows 알림)을 Task 9에서 기본값으로 바꾼다.
  - 오버레이 빈 틀(임시 테두리)이 고른 모서리에 보인다.
  - 오버레이 위를 클릭해도 게임이 클릭을 받는다.
  - 게임 포커스가 그대로다.
  - Alt+Tab으로 다른 창을 앞에 두면 오버레이가 숨는다.
  - F3을 누르면 오버레이가 숨거나 보인다.
- [ ] **Step 7: 커밋.** `feat(app): tauri shell, overlay follows game window`

### Task 9: 앱 연결 (폴더·로그 감시, 저장, 명령)

**Files:**
- Create: `src-tauri/src/{store.rs,watch.rs,commands.rs}`
- Modify: `src-tauri/src/main.rs`
- Test: `src-tauri/src/store.rs`, `src-tauri/src/watch.rs` 안 단위 테스트

**Interfaces:**
- Consumes: Task 2 `load_plan`/`validate`, Task 4 `to_build_file`/`write_build`, Task 5 `agent_dir`/`write_agent_files`, Task 6 `LogTail`/`restore`, Task 7 `Progress`/`Card`/`Marks`.
- Produces:
  - `Settings { log_path, corner: Corner, hotkey_eval: "F2", hotkey_toggle: "F3", card_mode: CardMode /* Overlay | Toast */, character: Option<String>, selected_build: Option<String> }` (빠진 값은 기본값), `State { marks: HashMap<String /*파일 이름*/, Marks> }`
  - `fn load_settings(dir) -> Settings`, `fn save_settings(dir, &Settings)`, `fn append_event(dir, &serde_json::Value)`(하루 한 파일 JSONL)
  - `pub enum ReloadAction { Show, RetryLater, ShowError }`, `fn reload_action(prev_failures: u8, parsed_ok: bool) -> ReloadAction`
  - Tauri 명령: `list_builds() -> Vec<BuildEntry { file, name, errors: Vec<Issue>, warnings: Vec<Issue> }>`, `select_build(file)`, `get_plan() -> Option<ResolvedPlan>`, `send_to_game() -> Result<String /*경로*/, String /*한국어 오류*/>`, `get_progress() -> ProgressView`, `set_character(name)`, `set_level(level)`, `mark_target(node_id, done)`, `mark_gem(game_id, done)`, `get_settings()/save_settings(s)`, `list_events(day)`
  - Tauri 이벤트: `card`(Card), `builds-changed`, `progress-changed`(ProgressView: 레벨, 지역, 막, 단계 번호, 본 캐릭터 목록. 캐릭터 이름은 화면에만 씀)

- [ ] **Step 1: 실패하는 테스트 작성.**

```rust
#[test] fn reload_waits_for_a_second_failure() {
    assert_eq!(reload_action(0, false), ReloadAction::RetryLater);
    assert_eq!(reload_action(1, false), ReloadAction::ShowError);
    assert_eq!(reload_action(1, true), ReloadAction::Show);
}
#[test] fn settings_fill_missing_fields_with_defaults() {
    // settings.json = {"corner":"top_left"} → hotkey_eval "F2", log_path 기본 경로
}
#[test] fn events_append_one_line_each() { /* 두 번 append → 파일 2줄, 각 줄이 JSON */ }
```

- [ ] **Step 2: 실패 확인.** `cargo test -p poe2-coach`
- [ ] **Step 3: 구현.**
  - 켤 때 `write_agent_files(agent_dir, <앱 실행 파일 폴더>\poe2-coach-cli.exe)`. 배포 묶음에는 `bundle.externalBin`으로 CLI를 넣는다.
  - 로그 경로: 설정의 경로에 파일이 없고 게임 창이 있으면 `<게임 exe 폴더>\logs\KakaoClient.txt`(없으면 `Client.txt`)를 쓰고 설정에 저장한다(설계 6.4).
  - `notify`로 `builds\`를 감시한다. 바뀐 파일은 500ms 기다렸다 읽고 `reload_action`을 따른다.
  - 로그 스레드: 시작할 때 `restore(RESTORE_BYTES)` → `Progress::from_restored`, 그다음 250ms마다 `poll`. 나온 카드는 `card_mode`에 따라 오버레이 이벤트나 Windows 알림(`tauri-plugin-notification`)으로 보내고 사건 기록에 쓴다.
  - 로그 파일이 없으면 `progress-changed`에 "게임 로그 미연결" 상태를 실어 보낸다.
- [ ] **Step 4: 통과 확인.** `cargo test -p poe2-coach` 통과.
- [ ] **Step 5: 수동 확인.** (화면은 Task 10 전이라 개발자 도구 콘솔에서 `invoke`로 확인)
  - 에이전트가 `builds\`에 빌드 파일을 쓰면 `list_builds`에 몇 초 안에 나온다.
  - `send_to_game` 후 BuildPlanner에 `AI코치 - …build`가 생긴다.
  - 게임에서 레벨이 오르면 2초 안에 `card` 이벤트가 온다.
- [ ] **Step 6: 커밋.** `feat(app): watch builds and game log, persist state`

### Task 10: 화면 (알림 카드와 코치 창)

**Files:**
- Create: `src/shared/{types.ts,api.ts,format.ts}`, `src/overlay/{App.tsx,Card.tsx,overlay.css}`, `src/companion/{App.tsx,BuildTab.tsx,ProgressTab.tsx,SettingsTab.tsx,companion.css}`
- Test: `src/shared/format.test.ts`

**Interfaces:**
- Consumes: Task 9 명령과 이벤트. `types.ts`는 Rust의 `Card`, `ResolvedPlan`, `ProgressView`, `Settings`, `BuildEntry`와 같은 모양(camelCase)이다.
- Produces: `gemStatus(level: number, fromLevel: number, done: boolean, nextLevel: number | null): '완료' | '다음' | '예정'`, `cardTitle(card: Card): string`, `CARD_SECONDS = 8`

- [ ] **Step 1: 실패하는 테스트 작성.**

```ts
test('gem status follows level and marks', () => {
  expect(gemStatus(10, 8, false, 12)).toBe('완료');   // 지난 레벨은 자동 완료
  expect(gemStatus(10, 10, false, 12)).toBe('다음');  // 이번 레벨
  expect(gemStatus(10, 12, false, 12)).toBe('예정');  // 이번 레벨에 젬이 있으면 다음 것은 예정
  expect(gemStatus(9, 12, false, 12)).toBe('다음');   // 이번 레벨에 없으면 가장 가까운 다음 레벨
  expect(gemStatus(5, 12, true, 12)).toBe('완료');    // 직접 표시
});
test('card titles are Korean', () => {
  expect(cardTitle({ kind: 'levelUp', level: 12, nextTarget: null, gems: [] })).toBe('레벨 12');
  expect(cardTitle({ kind: 'actChanged', act: { act: 2 }, stageTitle: null, tips: [] })).toBe('2막 시작');
  expect(cardTitle({ kind: 'repeatedDeath', areaId: 'G1_4', count: 3 })).toBe('같은 지역에서 3번째 사망');
});
```

  `gemStatus`의 `nextLevel` = 현재 레벨 이상인 계획 젬 레벨 중 가장 작은 값(호출하는 쪽이 계산).
- [ ] **Step 2: 실패 확인.** `npm test`
- [ ] **Step 3: 구현.** 모양은 `docs/mockups/Main.dc.html`(카드)과 `docs/mockups/Companion.dc.html`(코치 창)의 색·글꼴·간격을 따른다. 글꼴은 `@fontsource/noto-sans-kr`를 쓴다.
  - 오버레이: 카드는 최대 2장 쌓이고, 사건 카드는 `CARD_SECONDS` 뒤 사라진다. "평가 중"/평가 카드는 Task 12에서 붙인다.
  - `docs/game-checks.md`에 "게임을 다시 켜야 `.build`가 보인다"고 적혀 있으면 "게임에 가이드 보내기" 옆에 "게임을 다시 시작하면 반영돼요"를 보여준다(설계 4.3 #1).
  - 코치 창 탭: 빌드 가이드(빌드 고르기 목록과 검사 결과, 단계 선택, 젬 계획표, 장비 기준, 게임에 가이드 보내기, 목표 노드 완료 표시), 진행 기록(오늘 사건), 아이템 평가(Task 12), 코치에게 묻기(Task 13), 설정(로그 경로, 단축키, 카드 위치, 카드 방식, 캐릭터 고르기, 레벨 직접 바꾸기, Claude 연결 상태).
- [ ] **Step 4: 통과 확인.** `npm test` 통과.
- [ ] **Step 5: 수동 확인.** 게임에서 레벨업, 막 이동, 같은 지역 3번 사망 때 카드가 시안처럼 뜨는지 본다. 코치 창에서 빌드를 고르고 게임에 보내지는지 본다.
- [ ] **Step 6: 커밋.** `feat(ui): overlay cards and companion tabs`

---

## 3단계: 아이템 평가

### Task 11: 아이템 텍스트 해석과 오브 규칙

**Files:**
- Create: `crates/coach-core/src/{item.rs,orbs.rs}`, `crates/coach-core/data/orbs.json`, `crates/coach-core/tests/fixtures/items/en-rare-ring-advanced.txt`
- Test: `crates/coach-core/tests/item.rs`

**Interfaces:**
- Produces:
  - `pub enum Rarity { Normal, Magic, Rare, Unique, Other }`, `pub enum AffixKind { Prefix, Suffix }`
  - `pub struct ModLine { pub text: String, pub affix: Option<AffixKind>, pub tier: Option<u8> }` (고급 복사에서 한 옵션의 여러 줄은 한 `ModLine`으로 묶음, `text`는 줄바꿈으로 이음)
  - `pub struct ParsedItem { pub item_class: String, pub rarity: Rarity, pub name: Option<String>, pub base: String, pub item_level: Option<u8>, pub quality: Option<u8>, pub corrupted: bool, pub implicits: Vec<String>, pub explicits: Vec<ModLine>, pub advanced: bool }`
  - `pub fn parse_item(text: &str) -> Option<ParsedItem>`
  - `pub struct OpenSlots { pub prefix: Option<u8>, pub suffix: Option<u8>, pub any: Option<u8> }`, `pub fn open_slots(item: &ParsedItem) -> OpenSlots`
  - `pub enum NeedsOpen { Nothing, Any, Prefix, Suffix }`, `pub struct OrbRule { pub id, pub name_ko, pub name_en, pub rarities: Vec<Rarity>, pub needs_open: NeedsOpen, pub needs_explicit: bool, pub effect_ko, pub risk_ko, pub source_url }`
  - `pub fn orb_rules() -> &'static [OrbRule]`, `pub fn applicable_orbs<'a>(item: &ParsedItem, slots: &OpenSlots) -> Vec<&'a OrbRule>`
  - `pub fn slots_for_item_class(item_class: &str) -> Vec<SlotKind>` (영어와 Task G의 한국어 아이템 종류 이름)

- [ ] **Step 1: `orbs.json` 채우기.** 설계 6.6.1의 기본 오브(변화, 확장, 제왕, 연금술, 엑잘티드, 카오스, 소멸, 신성, 바알)를 현재 패치 기준으로 poe2db.tw(한국어 이름은 poe2db.tw/kr)와 poe2wiki.net에서 확인해 적는다. 항목마다 `source_url`을 넣는다.
- [ ] **Step 2: 실패하는 테스트 작성.** 한국어 테스트는 Task G 샘플 파일 이름을 쓴다. 아래 영어 샘플(`en-rare-ring-advanced.txt`)은 직접 만든다.

```
Item Class: Rings
Rarity: Rare
Grim Loop
Ruby Ring
--------
Item Level: 52
--------
+25% to Fire Resistance (implicit)
--------
{ Prefix Modifier "Healthy" (Tier: 6) — Life }
+60(60-69) to maximum Life
{ Prefix Modifier "Hale" (Tier: 3) — Life, Mana }
+20 to maximum Life
+15 to maximum Mana
{ Suffix Modifier "of the Kiln" (Tier: 4) — Elemental, Fire, Resistance }
+28(26-30)% to Fire Resistance
```

```rust
#[test] fn non_item_text_is_none() { assert!(parse_item("hello").is_none()); }
#[test] fn advanced_copy_counts_affixes_and_groups_hybrid_lines() {
    let i = parse_item(include_str!("fixtures/items/en-rare-ring-advanced.txt")).unwrap();
    assert_eq!(i.explicits.len(), 3);
    assert_eq!(open_slots(&i), OpenSlots { prefix: Some(1), suffix: Some(2), any: Some(3) });
}
#[test] fn basic_copy_leaves_slots_unknown() { /* Task G의 rare-*-basic.txt → advanced false, 모두 None */ }
#[test] fn korean_advanced_copy_is_parsed() { /* Task G의 rare-*-advanced.txt → advanced true, prefix·suffix Some */ }
#[test] fn corrupted_item_gets_no_orbs() { /* 타락 샘플 → applicable_orbs 비어 있음 */ }
#[test] fn exalted_needs_an_open_slot() { /* 접두·접미가 다 찬 희귀 → exalted 없음, chaos 있음 */ }
#[test] fn unknown_slots_exclude_orbs_that_need_space() { /* basic 희귀 → needs_open != Nothing 인 오브 없음 */ }
#[test] fn every_orb_rule_has_korean_name_and_source() {
    for r in orb_rules() { assert!(!r.name_ko.is_empty() && r.source_url.starts_with("https://")); }
}
```

- [ ] **Step 3: 실패 확인.** `cargo test -p coach-core --test item`
- [ ] **Step 4: 구현.** 구역은 `--------`로 나눈다. 머리말 이름(아이템 종류, 희귀도, 아이템 레벨, 품질, 타락)은 영어와 한국어 이름표를 표 하나에 둔다. 한국어 이름표는 Task G 샘플에서 가져온다. 남은 자리: 희귀 3/3, 마법 1/1. 고급 복사일 때만 계산하고, 아니면 모두 `None`이다(설계 6.6 4단계). Task G에서 고급 복사가 안 되면 설계 4.3 #3의 대안을 따른다.
- [ ] **Step 5: 통과 확인.** → 8개 통과.
- [ ] **Step 6: 커밋.** `feat(core): item text parsing and orb rules`

### Task 12: Claude 연결, 아이템 평가, 사망 조언

**Files:**
- Create: `crates/coach-core/src/prompts.rs`, `src-tauri/src/{claude.rs,hotkeys.rs}`, `src/companion/ItemsTab.tsx`
- Modify: `crates/coach-core/src/progress.rs`(`Card`에 변형 추가), `src-tauri/src/main.rs`, `src/overlay/App.tsx`, `src/shared/types.ts`
- Test: `crates/coach-core/tests/prompts.rs`, `src-tauri/src/claude.rs` 안 단위 테스트(SDK 모의 객체)

**Interfaces:**
- Consumes: Task 11 `ParsedItem`/`OpenSlots`/`applicable_orbs`/`slots_for_item_class`, Task 7 `current_stage`, Task 2 `ResolvedPlan`.
- Produces:
  - `pub enum Effort { Low, Medium }`
  - `pub struct ItemEvalRequest { pub system: String, pub build_context: String, pub user: String, pub allowed_orbs: Vec<String>, pub effort: Effort }`
  - `pub fn item_eval_request(plan: &ResolvedPlan, stage: usize, item: &ParsedItem, slots: &OpenSlots, orbs: &[&OrbRule]) -> ItemEvalRequest`
  - `#[derive(Deserialize, JsonSchema)] pub struct ItemVerdict { pub verdict: Fit /* Fit | Maybe | Poor, serde lowercase */, pub good_mods: Vec<ModReason { mod_text, reason }>, pub weak_mods: Vec<String>, pub orb: String, pub orb_reason: String, pub summary: String }`
  - `pub fn sanitize_verdict(v: ItemVerdict, allowed: &[String]) -> ItemVerdict` (목록에 없는 오브 → `"없음"`)
  - `pub struct TextRequest { pub system: String, pub build_context: String, pub user: String, pub effort: Effort }`, `pub fn death_advice_request(plan: &ResolvedPlan, stage: usize, area_id: &str, count: u32) -> TextRequest`
  - `pub const SYSTEM_RULES_KO: &str` (설계 6.8 고정 규칙 다섯 줄)
  - 앱: `ClaudeClient::from_env() -> Result<Self, CoachError>`, `ClaudeClient::with_client(anthropic::Client) -> Self`(테스트용), `async fn evaluate_item(&self, r: ItemEvalRequest) -> Result<ItemVerdict, CoachError>`, `async fn death_advice(&self, r: TextRequest) -> Result<String, CoachError>`, `pub enum CoachError { NoCredentials, Network, Refused, Timeout, Other(String) }`, `fn message_ko(&self) -> &'static str`
  - 카드 추가: `Card::ItemPending`, `Card::ItemResult { verdict: ItemVerdict, open_slots: OpenSlots }`, `Card::NoItem`, `Card::Error { message_ko }`

- [ ] **Step 1: 실패하는 테스트 작성.**

```rust
// tests/prompts.rs
#[test] fn eval_request_uses_current_stage_slot_criteria() {
    // 반지 아이템 + 1단계 → user에 1단계 ring1/ring2의 wanted_mods_ko가 들어감, 2단계 것은 없음
}
#[test] fn eval_request_lists_only_applicable_orbs() { /* allowed_orbs == applicable_orbs의 name_ko */ }
#[test] fn eval_request_has_no_character_name() {
    // 계획 이름·요약 어디에도 없는 "TestChar"가 system/build_context/user 어디에도 없음
}
#[test] fn orb_outside_list_becomes_none() {
    let v = sanitize_verdict(verdict_with_orb("신성한 오브"), &["카오스 오브".into()]);
    assert_eq!(v.orb, "없음");
}
#[test] fn rules_are_in_system_prompt() { assert!(item_eval_request(..).system.contains("받은 정보만")); }
```

```rust
// src-tauri/src/claude.rs (anthropic test-util 모의 객체)
#[tokio::test] async fn parses_verdict_json() {
    let api = MockHttpClient::new();
    api.push_message(Message::mock(r#"{"verdict":"fit","good_mods":[],"weak_mods":[],"orb":"없음","orb_reason":"","summary":"좋아요"}"#));
    let v = ClaudeClient::with_client(api.client()).evaluate_item(sample_request()).await.unwrap();
    assert_eq!(v.summary, "좋아요");
}
#[tokio::test] async fn refusal_becomes_coach_error() {
    // stop_reason refusal인 모의 응답 → Err(CoachError::Refused)
}
```

- [ ] **Step 2: 실패 확인.** `cargo test -p coach-core --test prompts && cargo test -p poe2-coach claude`
- [ ] **Step 3: 구현.**
  - `prompts.rs`: `build_context` = `summary_ko` + 현재 단계 제목·레벨 구간·젬·슬롯 기준. 프롬프트 캐싱을 위해 시스템 → 빌드 맥락 순서로 앞에 둔다.
  - `claude.rs`: 위에서 정한 요청 타입을 SDK 호출로 바꾸는 얇은 어댑터다. SDK 이름은 설치된 크레이트의 `api.md`에서 확인한다(추측 금지).
    - 기본: `client.messages().parse::<ItemVerdict>(params)`(`schemars` 기능). 모델은 `claude-opus-5-5`, 시스템 블록에 `CacheControl::ephemeral()`, `OutputConfig::new().effort(...)`.
    - 거절 대비: `client.beta().messages()`에 `add_beta("server-side-fallback-2026-07-01")`와 `fallbacks(BetaFallbacksParam::Default)`를 붙인다. beta 쪽에 `parse`가 없으면 `parse`를 쓰고 fallbacks는 빼며, `StopReason::Refusal`을 `Refused`로 바꾼다. 어느 쪽을 택했는지 커밋 메시지에 적는다.
    - 요청 제한 시간 30초(`.timeout(Duration::from_secs(30))`).
    - `schemars` 버전은 `anthropic`이 쓰는 것과 같게 맞춘다(`cargo tree -i schemars`).
  - `hotkeys.rs`:
    - F2를 누를 때 평가 카드가 떠 있으면 닫는다.
    - 아니면 클립보드를 **한 번** 읽는다(`tauri-plugin-clipboard-manager`). `parse_item`이 `None`이면 `NoItem`을 보낸다.
    - 아이템이면 `ItemPending` → `evaluate_item` → `sanitize_verdict` → `ItemResult`를 보내고 `history/items.jsonl`에 쓴다. 오류는 `Error` 카드로 보낸다.
    - 빌드가 없거나 아이템 종류에 맞는 슬롯 기준이 없으면 AI를 호출하지 않고 `Error` 카드("이 장비 부위의 기준이 빌드에 없어요")를 보낸다.
  - `RepeatedDeath` 카드가 나오면 `death_advice`로 1~2문장을 받아 같은 카드에 붙인다. 실패하면 조언 없이 둔다.
  - 코치 창 "아이템 평가" 탭에 `items.jsonl` 목록과 상세를 보여준다.
- [ ] **Step 4: 통과 확인.** 위 두 명령 통과.
- [ ] **Step 5: 수동 확인.**
  - `ant auth login` 상태에서 게임 아이템을 Ctrl+Alt+C → F2를 누르면 10초 안에 평가 카드가 뜬다. 고급 복사면 남은 자리 수가 정확하다.
  - 네트워크를 끄고 F2를 누르면 30초 안에 "Claude에 연결하지 못했어요" 카드가 뜨고 앱이 계속 돈다.
  - `ANTHROPIC_API_KEY`도 프로필도 없는 상태에서 앱을 켜면 설정 탭의 "Claude 연결 상태"에 `ant auth login` 안내가 나온다.
- [ ] **Step 6: 커밋.** `feat: item evaluation and death advice with Claude`

---

## 4단계: 코치에게 묻기

### Task 13: 코치 대화

**Files:**
- Modify: `crates/coach-core/src/prompts.rs`, `src-tauri/src/claude.rs`, `src-tauri/src/commands.rs`
- Create: `src/companion/ChatTab.tsx`
- Test: `crates/coach-core/tests/prompts.rs`에 추가

**Interfaces:**
- Consumes: Task 12 `ClaudeClient`, Task 11 `orb_rules`, Task 9 사건 기록.
- Produces:
  - `pub const WEB_SEARCH_TOOL: &str = "web_search_20260318";`, `pub const WEB_SEARCH_DOMAINS: [&str; 6]`(Global Constraints 순서대로)
  - `pub struct ChatTurn { pub role: Role, pub text: String }`, `pub struct ChatContext { pub stage: Option<usize>, pub level: u8, pub area_id: Option<String>, pub recent_events: Vec<String>, pub recent_evals: Vec<String> }` (캐릭터 이름 필드 없음)
  - `pub struct ChatRequest { pub system: String, pub build_context: String, pub messages: Vec<ChatTurn>, pub web_search_domains: Vec<&'static str>, pub effort: Effort }`, `pub fn chat_request(plan: Option<&ResolvedPlan>, ctx: &ChatContext, history: &[ChatTurn], question: &str) -> ChatRequest` (지난 대화는 최근 20개만)
  - 앱: `async fn chat_stream(&self, r: ChatRequest, on_text: impl FnMut(&str)) -> Result<String, CoachError>`, Tauri 명령 `chat_send(question)`, 이벤트 `chat-delta`, `chat-done`

- [ ] **Step 1: 실패하는 테스트 작성.**

```rust
#[test] fn chat_allows_only_poe2_sites() {
    let r = chat_request(Some(&plan()), &ctx(), &[], "보스 공략 알려줘");
    assert_eq!(r.web_search_domains, WEB_SEARCH_DOMAINS.to_vec());
}
#[test] fn chat_system_asks_for_sources_and_patch_caveat() {
    let s = chat_request(None, &ctx(), &[], "q").system;
    assert!(s.contains("출처") && s.contains("패치로 바뀌었을 수 있어요"));
}
#[test] fn chat_context_includes_orb_rules() { /* build_context에 orb_rules의 name_ko가 모두 있음 */ }
#[test] fn chat_keeps_last_20_turns() { /* history 30개 → messages = 최근 20 + 질문 1 */ }
```

- [ ] **Step 2: 실패 확인.** `cargo test -p coach-core --test prompts`
- [ ] **Step 3: 구현.**
  - 대화 시스템 프롬프트는 설계 6.7을 따른다. 일반 질문에 답한다. 웹 검색 결과에 출처를 붙인다. 검색 없이 답하면 "패치로 바뀌었을 수 있어요"를 붙인다. 오브 효과는 규칙표에 있는 것만 단정한다.
  - `claude.rs`: 스트리밍 `create_stream(params).accumulate()` → `text_delta()`를 `chat-delta`로 보낸다. 서버 도구 `web_search_20260318`과 `allowed_domains`의 Rust 타입 이름은 크레이트 `api.md`에서 확인한다. 노력 수준은 `medium`.
  - 대화 탭은 시안 C의 "코치에게 묻기"를 따른다. 대화 기록은 앱을 끄면 지운다(1차 범위).
- [ ] **Step 4: 통과 확인.** `cargo test -p coach-core --test prompts` 통과.
- [ ] **Step 5: 수동 확인.** "2막 보스 패턴 알려줘"를 물으면 글이 조금씩 나오고 출처 링크가 붙는지 본다. "카오스 오브 써도 돼?"를 물으면 규칙표 범위에서 답하는지 본다.
- [ ] **Step 6: 커밋.** `feat: coach chat with POE2-limited web search`

---

## 끝난 뒤

- 전체 테스트: `cargo test --workspace && npm test`
- 설계 8절 성공 기준을 하나씩 게임에서 확인하고 `docs/game-checks.md`에 결과를 적는다.
