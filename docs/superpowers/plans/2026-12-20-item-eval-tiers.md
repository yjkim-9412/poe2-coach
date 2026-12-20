# 아이템 평가 확장 Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** 빠른 평가·상세 평가, 접두·접미와 등급, 오브별 확률, 강력 추천을 앱에 넣는다.

**Architecture:** 갱신 스크립트가 세 출처(EE2 한국어 문장, PoB2 옵션·베이스, poe2db 가중치)를 `coach-core/data`의 JSON 두 개로 만든다. `coach-core`에 데이터 읽기(`mods.rs`), 아이템 줄 → 옵션 잇기와 빈 자리(`reading.rs`), 확률(`odds.rs`), 빠른 평가과 강력 추천(`judge.rs`)을 더한다. 화면은 계산하지 않고 `coach-core`가 만든 숫자를 그대로 보여 준다.

**Tech Stack:** Rust (coach-core, coach-cli, src-tauri), Node 스크립트, React + TS.

**Spec:** `docs/superpowers/specs/2026-12-19-item-eval-tiers-design.md`

## Global Constraints

- 화면 글자는 모두 한국어. 확률에는 "(추정)"을 붙인다. 카오스·소멸의 "좋은 옵션이 빠질 확률"만 정확한 값이라 붙이지 않는다.
- 앱은 게임 중에 아무것도 내려받지 않는다. 데이터는 `node tools/gen-mods.mjs`로만 만든다.
- 빠른 평가는 AI를 호출하지 않고, 네트워크 없이 1초 안에 끝난다.
- 캐릭터 이름은 AI로 보내지 않는다.
- 커밋하지 않는다(이 작업의 지시). 다른 세션이 고치는 파일(`progress.rs`, `pob.rs`, `roadmap.rs`, `commands.rs`, `App.tsx`, `BuildTab.tsx`, `SettingsTab.tsx`, `companion.css`, `shared/types.ts`, `shared/format.ts`, `roadmap/`, `tree.ts`)은 그 세션이 커밋하기 전에는 고치지 않는다.
- poe2db 가중치: CC BY-NC-SA 3.0, Krakenbul 추정치. `SOURCES.md`에 적는다.

## Review Focus

1. 카카오 실제 복사 글의 옵션 문장이 EE2 문장과 다를 때: 그 줄은 "미확인 옵션"이 되고 앱은 멈추지 않는다. (Task 2 테스트)
2. 마법 아이템 이름 줄(`싸맨 육척봉 - 위험`)에서 베이스 찾기: 알려진 베이스 이름 중 가장 긴 것이 포함되면 그것. (Task 2 테스트)
3. 수치 범위가 가운데 끼인 줄(`치명타 확률 12(10-16)% 증가`)과 `+` 부호: 둘 다 지운 뒤 맞춘다. (Task 2 테스트)
4. 같은 한국어 문장이 지역·전역 두 번호로 이어질 때: 그 베이스에 붙을 수 있는 옵션으로 하나를 고른다. (Task 2 테스트)
5. 빈 자리가 0인 쪽만 남은 오브: 확률 0%와 "자리가 가득 차서" 문장, 오브는 목록에서 빠지지 않는다. (Task 3 테스트)

---

### Task 1: 데이터 스크립트와 데이터 파일

**Files:**
- Create: `tools/gen-mods.mjs`
- Create: `crates/coach-core/data/mods.json`, `crates/coach-core/data/items.json`
- Modify: `crates/coach-core/data/SOURCES.md` (뒤에 절을 더함; `gen-data.mjs`가 덮어쓰는 앞부분과 겹치지 않게 `gen-mods.mjs`는 자기 절만 바꾼다)

**Produces (JSON 모양):**
- `mods.json`: `{ "mods": [{ "id", "group", "affix": "prefix"|"suffix", "level", "stats": [u32], "spawn": [[tag, weight]] }], "stats": [{ "hash": u32, "ko": [문장틀] }], "weights": { "<poe2db 페이지>": { "<mod id>": u32 } } }`
- `items.json`: `{ "bases": [{ "ko", "en", "class", "tags": [..], "page" }], "uniques": [{ "ko", "en", "base_en" }] }`

- [ ] 스크립트: EE2 `stats.ndjson`·`items.ndjson`, PoB2 `ModItem.lua`·`Bases/*.lua`를 `gen-data.mjs`처럼 커밋을 고정해 받는다. poe2db 페이지는 베이스 종류와 태그로 이름을 정한다(방어구는 `Gloves_str`, `Gloves_dex_int`처럼 속성 태그를 붙인다). 각 페이지의 `new ModsView({...}).normal`에서 `(Name, Level, 접두/접미, ModFamilyList[0])`로 PoB2 옵션과 이어 `DropChance`를 가중치로 쓴다.
- [ ] 거른다: 접두·접미이고, 어떤 장비 태그에 가중치가 0이 아닌 옵션만. 문장틀은 그 옵션들의 거래 번호에 이어진 것만.
- [ ] 크게 실패한다: 페이지가 없거나 ModsView가 없으면, 수가 의심스러우면(옵션 < 800, 베이스 < 300). 이어지지 않은 옵션 수, 자리가 양쪽인 번호 수를 출력한다.
- [ ] 실행: `node tools/gen-mods.mjs` → 두 파일과 SOURCES.md 절. 크기를 출력한다(합쳐서 1.5MB 아래를 기대).

### Task 2: 데이터 읽기와 아이템 줄 잇기 (`mods.rs`, `reading.rs`)

**Files:**
- Create: `crates/coach-core/src/mods.rs`, `crates/coach-core/src/reading.rs`
- Modify: `crates/coach-core/src/lib.rs`, `crates/coach-core/src/item.rs` (`AffixKind`에 `Deserialize`)
- Test: `crates/coach-core/tests/reading.rs`

**Produces:**
- `ModData::bundled() -> &'static ModData`; `ModData::base_of(&ParsedItem) -> Option<&BaseDef>`; `ModData::stats_for(line: &str) -> &[u32]`; `ModData::spawn_weight(&ModDef, &BaseDef) -> u32`; `ModData::find_stats(q) / find_items(q)` (CLI용).
- `normalize_line(&str) -> String`: 범위 `(a-b)`와 `(augmented)` 같은 꼬리를 지우고 `[+-]?숫자`를 `#`로.
- `read_item(&ParsedItem) -> Reading { base: Option<&BaseDef>, lines: Vec<LineRead>, slots: OpenSlots }`; `LineRead { group: Option<String>, affix: Option<AffixKind>, tier: Option<u8>, best_tier: Option<u8>, stats: Vec<u32>, known: bool }`.
- 등급: 그 베이스에 붙을 수 있는 같은 묶음·같은 자리 옵션을 레벨 높은 순으로 세운 순위. 최고 등급 = 아이템 레벨 이하 중 가장 좋은 순위.

- [ ] 테스트: `ko-magic-quarterstaff-advanced.txt` → 베이스 `싸맨 육척봉`, 줄 하나가 접미·등급 6, 빈 자리 접두 1·접미 0.
- [ ] 테스트: 일반 복사 `냉기 저항 +30%`(반지) → 자리 접미(데이터로), 등급 없음.
- [ ] 테스트: 확인되지 않은 문장 한 줄 → `known=false`, 일반 복사면 빈 옵션 자리: 확인 불가, 고급 복사면 머리줄을 기준으로 빈자리를 계산한다.
- [ ] 테스트: 하이브리드(두 줄 한 머리) 한 옵션으로 이어짐; 지역·전역 같은 문장 → 베이스에 붙는 쪽.
- [ ] 구현 후 `cargo test -p coach-core --test reading` 통과.

### Task 3: 확률 (`odds.rs`)

**Files:** Create `crates/coach-core/src/odds.rs`; Modify `crates/coach-core/data/orbs.json`(`rarity_rank`), `crates/coach-core/src/orbs.rs`; Test `crates/coach-core/tests/odds.rs`

**Produces:**
- `WantedRank { label_ko: String, stats: Vec<u32>, affix: Option<AffixKind>, exact: bool }`
- `orb_odds(item: &ParsedItem, reading: &Reading, wanted: &[WantedRank], orbs: &[&OrbRule]) -> Vec<OrbOdds>`
- `OrbOdds { orb_id, name_ko, wanted: Option<f32>, high_tier: Option<f32>, ranks: Vec<RankOdds { label_ko, chance, high_tier, blocked: Option<AffixKind> }>, lose_good: Option<f32> }`. 가중치 없이 셌는지는 `reading.pool`의 `by_count`로 본다. 빈 자리는 `reading.slots` 하나에서 센다(`item::count_slots`).

규칙은 설계 5.6 그대로: 열린 쪽만, 같은 묶음 제외, 레벨 ≤ 아이템 레벨, 가중치 없으면 풀 중앙값, 풀에 하나도 없으면 개수(`by_count=true`). 카오스는 빠질 줄마다 풀을 다시 세어 평균. 연금술 1−(1−p)^4. 신성한·바알은 숫자 없음. 빈 자리를 모르면 `wanted`·`high_tier`는 `None`.

- [ ] 테스트: 접두 3·접미 2 희귀 + 엑잘티드 → 풀에 접미만, 접두 원하는 옵션은 `full_side_wants`에, 확률은 접미 원하는 옵션만으로.
- [ ] 테스트: 접미 하나인 마법 + 확장 → 접두만.
- [ ] 테스트: 3·3 희귀 + 카오스 → `lose_good` = 원하는 줄 수 ÷ 전체 줄 수(미확인 옵션 포함).
- [ ] 테스트: 빈 옵션 자리: 확인 불가 → `wanted=None`.

### Task 4: 빠른 평가과 강력 추천 (`judge.rs`)

**Files:** Create `crates/coach-core/src/judge.rs`; Test `crates/coach-core/tests/judge.rs`

**Produces:**
- `wanted_ranks(&SlotPlan) -> Vec<WantedRank>` (`wanted_stats`가 없으면 한국어 낱말로 비슷하게, `exact=false`)
- `AppEval { strong: Strong, fit: Fit, key_numbers: Vec<KeyNumber>, line_ko: String, orb_odds: Vec<OrbOdds>, short_orb: Option<ShortOrb>, notes_ko: Vec<String> }`; `Strong::{None, KeyItem{why_ko, found}, HighTier}`
- `app_eval(item, reading, slot_plans, key_items, orbs) -> AppEval`

규칙: 원하는 옵션이 하나라도 있으면 Fit, 일치하는 옵션이 없고 미확인 옵션이 남아 있으면 Maybe, 그 밖에는 Poor. A: 고유 이름 또는 일반 아이템 + 베이스 + 최소 레벨. B: 상위 3순위 중 2개(2순위뿐이면 2개 모두)가 `tier ≤ best_tier + 2`, `exact` 순위만, 등급을 알 때만. 빠른 평가의 오브 추천: 진화·확장, Fit이고 원하는 확률 ≥ 10%면 ✓.

- [ ] 테스트: B 경계(2단계 안/밖), A 고유·베이스·최소 레벨, 핵심 베이스의 희귀는 A 아님, 원소 저항 두 줄은 한 순위.

### Task 5: 빌드 파일, CLI, 에이전트 안내

**Files:** Modify `crates/coach-core/src/plan.rs`, `data/build-plan.schema.json`, `data/example-plan.json`, `src/agents.rs`, `crates/coach-cli/src/main.rs`; Test `tests/plan.rs`, `crates/coach-cli/tests/cli.rs`

- `FORMAT = "poe2-coach/build-plan@2"`, `@1`도 받는다.
- `BuildPlan.key_items: Vec<KeyItem>`; `KeyItem { slot, kind: KeyKind, #[serde(rename = "ref")] item_ref, why_ko, from_stage: Option<u8>, min_item_level: Option<u8> }`.
- `SlotPlan.wanted_stats: Vec<WantedStat>`; `WantedStat { stats: Vec<u32>, affix: Option<AffixKind> }`. 있으면 `wanted_mods_ko`와 길이가 같아야 한다.
- 검사 오류: 등록되지 않은 `ref`(후보 5개), 종류가 다른 `ref`, 등록되지 않은 옵션 번호, 자리가 섞였는데 `affix` 없음, 데이터와 다른 `affix`.
- `ResolvedPlan.key_items: Vec<ResolvedKeyItem>`(한국어 이름 포함).
- CLI `find stat <글>`, `find item <이름>`.

- [ ] 테스트마다 오류 경로와 한국어 문장을 확인. 예시 파일은 `@2`로 새 필드를 넣고 스키마 검사를 통과.

### Task 6: 상세 평가 요청과 답 (`prompts.rs`)

**Files:** Modify `crates/coach-core/src/prompts.rs`; Test `tests/prompts.rs`

- `item_eval_request_detailed(plan, stage, item, reading, app, orbs)` (짧은 요청 `item_eval_request`는 그대로): 속성 줄마다 `[접두, 등급 2 / 이 아이템 레벨의 최고 1]`(한 번만), 오브별 확률 표, 오브 희귀도 순서(`orbs.json`의 `rarity_rank`)를 넣는다.
- `ItemVerdict.orb_calls: Vec<OrbCall { orb, apply, reason }>` (`#[serde(default)]`), `sanitize_verdict`가 목록 밖 오브를 뺀다.

### Task 7: 단축키 흐름, 설정, 카드, 탭 (다른 세션 커밋 뒤)

**Files:** `src-tauri/src/hotkeys.rs`, `store.rs`, `commands.rs`, `progress.rs`(Card), `src/shared/types.ts`, `src/overlay/Card.tsx`, `src/companion/ItemsTab.tsx`, `SettingsTab.tsx`, `BuildTab.tsx`, `tools/gen-mods.mjs`(아이콘)

- 설정 `item_eval_mode`(auto/level/short/detailed), `eval_level`(65), `hotkey_eval_detailed`(Shift+F2, 같은 키 검사).
- 빠른 평가: `prepare`가 `AppEval`만으로 카드를 만든다. 상세 평가: `AppEval` 카드를 먼저 띄우고 AI 답을 이어 붙인다.
- 카드 헤더는 "· 빠른 평가"와 "· 상세 평가"로 구분한다. 설정에는 "1회 상세 평가 키"를 쓴다.
- 빠른 평가에서는 "✓ 쓸 만해요 / ✕ 패스해요"와 "AI 호출 없이 바로 평가했어요."를 표시한다. 상세 평가에서는 "AI 분석 중…" 이후 카드와 아이템 평가 탭에 같은 판정(맞음 · 애매함 · 안 맞음)을 쓴다.
- 오버레이 카드와 코치 창의 오브 판정은 "✓ 사용 추천 / ✕ 사용 비추천"으로 통일한다. 추천 문장은 "확장의 오브를 사용해 보세요 — 원하는 옵션이 붙을 확률 15% (추정)", 추천할 오브가 없으면 "추천할 기초 오브가 없어요."로 표시한다.
- 옵션명 뒤의 이/가, 은/는은 `particle`로 선택하거나 "'{옵션명}' 옵션이"처럼 쓴다. 상위 등급 범위는 옵션별 최고 등급과 그다음 등급으로 표시한다(최고 3등급이면 "상위 등급(3~4등급)").
- 빈자리는 "접두 ■■■ 가득 참 · 접미 ■■□ 1자리 남음" 또는 "빈 옵션 자리: 확인 불가"로 표시한다. 아이템 평가 탭에는 "필터", 빌드 가이드에는 "핵심 아이템 4개 중 N개 발견", "✓ 발견"을 쓴다.
- 기록에 `mode`, `strong`, `model: "app"` 등.

### Task 8: 마무리

- [ ] `cargo test --workspace`, `npm test`, `npm run build`
- [ ] `/simplify`를 코드에 돌린다(사용자 요청).
- [ ] 게임 확인: 카카오에서 Ctrl+Alt+C로 복사한 아이템 5개쯤(희귀·마법, 무기 포함)으로 Task 2의 잇기를 확인한다.
