# 내 장비 · 장비 동기화 · 개별 리뷰 Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: superpowers:executing-plans. Steps use checkbox (`- [ ]`) syntax.

**Goal:** 동반 창에 "내 장비" 탭을 넣는다. 장비를 PoB 빌드 코드(클립보드)나 XML 파일에서 읽어 부위별로 보여 주고, 앱이 바로 판단하고(AI 없음), 누른 장비만 AI 리뷰를 받는다. 레벨업·마을 진입 때 다시 동기화하라고 알려 준다.

**Design:** 사용자가 승인한 시안 https://claude.ai/artifact/Q52cxWYhiQ1iikjvteakSp (Main · Review · SyncSettings · SyncStates, canvas.json 메모). 다시 브레인스토밍하지 않는다.

**Architecture:** 계산은 모두 `coach-core`에서 하고 화면은 받은 값을 그대로 보여 준다(아이템 평가 설계와 같은 원칙).
- `coach-core/src/gear.rs`: PoB XML의 `<Items>`·`<Slot>`·`<PlayerStat>` 읽기, 장비 → `ParsedItem`(한국어 줄), 저항(PoB 계산값 우선, 없으면 장비 합), 이전 장비와 비교, 저장 파일 `gear.json`.
- `coach-core/src/gear_view.rs`: 부위별 판단(아이템 평가의 `reading::read_item` + `judge::app_eval` 공개 API만 사용), 저항 표, "먼저 바꿀 곳", 핵심 아이템 착용 수, AI 요청(아이템 옵션 · 빌드가 원하는 옵션 · 저항 값만).
- `coach-core/src/gear_sync.rs`: 다시 동기화 알림 규칙(레벨 5 상승, 마을·은신처 진입, 게임 꺼짐이면 아무것도 안 함), 동기화 줄 상태.
- `src-tauri/src/gear.rs`: 명령(`get_gear`, `gear_sync_now`, `gear_review`, `gear_settings`, `gear_pick_file`, `gear_save_item`), XML 파일 지켜보기 스레드, 로그 이벤트 → 알림, 게임 위 토스트.
- 화면: `src/companion/GearTab.tsx`, `src/companion/gear/*`, `src/shared/gear.ts`(타입·순수 함수), `src/overlay/GearToast.tsx`.

## Global Constraints

- 부르는 이름은 "동기화". "싱크"는 쓰지 않는다.
- 게임 메모리를 읽지 않고, 화면을 찍지 않고, 게임에 입력을 보내지 않는다.
- 클립보드는 '지금 동기화'를 한 번 누를 때 한 번만 읽는다.
- 캐릭터 이름 · 계정 이름 · 빌드 코드 원문은 AI로 보내지 않는다. AI에는 아이템 옵션, 빌드가 원하는 옵션, 저항 값만 간다.
- 토큰·쿠키를 채팅으로 받지 않는다. ④ 카카오 계정 연결은 "지금은 못 만들어요"로만 보여 주고 아무것도 만들지 않는다(GGG가 새 OAuth 앱을 받지 않음; PoB의 client id나 문서에 없는 카카오 주소는 규정 위반).
- 커밋하지 않는다.
- 다른 세션(아이템 평가)이 끝났다는 연락 전에는 새 파일, `pob.rs`·`tests/pob.rs`, `lib.rs`의 `pub mod` 한 줄만 고친다. 공유 파일 연결(Task 6)은 그 뒤에.

## Review Focus

1. 장비 줄이 영어(PoB 데스크톱)든 한국어든 같은 판단: 영어 줄은 옵션 데이터의 영어 문장틀로 번호를 찾고 한국어 문장틀로 바꾼 뒤 `read_item`에 넘긴다. 모르는 줄은 그대로 두고 "미확인 옵션"이 된다.
2. 저항: `PlayerStat`의 `FireResist`·`ColdResist`·`LightningResist`·`ChaosResist`(+`…OverCap`)가 하나라도 있으면 PoB 계산값, 없으면 장비 옵션 합 + "장비만 · 패시브 빠짐".
3. 활성 아이템 세트(`activeItemSet`)와 두 번째 무기 세트(`useSecondWeaponSet`), 옛 형식(`<Items>` 바로 아래 `<Slot>`).
4. 같은 아이템의 AI 리뷰: 질문 해시가 같으면 저장된 리뷰(AI 안 부름). 질문은 다르지만 아이템 해시가 같으면 "예전 기준"으로 보여 주고 "다시 묻기".
5. 알림이 너무 잦지 않게: 레벨 알림은 마지막 동기화 레벨에서 5 오를 때마다 한 번, 마을 알림은 마지막 동기화·알림에서 10분이 지났을 때만, 동기화한 적이 없으면 없음.

---

### Task 1: PoB XML 꺼내기 (`pob.rs`)

- [ ] `pob::xml_of(code) -> Result<String, PobError>`: 코드나 XML을 받아 XML 글을 돌려준다. `decode`는 이것을 쓴다.
- [ ] 테스트: 코드와 그 XML이 같은 글을 준다.

### Task 2: 장비 모델 (`gear.rs`, `tests/gear.rs`)

- [ ] `GearSlot` 10곳(무기·보조·투구·갑옷·장갑·신발·목걸이·반지 왼쪽·반지 오른쪽·허리띠)과 PoB 슬롯 이름, `SlotKind`.
- [ ] `read_gear(code) -> Result<GearRead, GearError>`: 활성 세트의 슬롯, 플라스크·부적 목록, 레벨, PoB 계산 저항. 장비가 하나도 없으면 오류(캐릭터를 불러온 코드가 아님).
- [ ] PoB 아이템 글 읽기: `Rarity:`·이름·베이스, `Item Level:`, `Quality:`, `Implicits: N`, `{…}` 표시 지우기, `{rune}`/`{enchant}` 줄은 옵션에서 빼고 저항 합에만, `Corrupted`.
- [ ] 영어 줄 → 한국어 줄, 베이스·고유 이름 한국어로, 아이템 종류(`slots_for_item_class`가 아는 이름).
- [ ] `GearItem::to_parsed()`(판단용 `ParsedItem`), `GearItem::from_eval(json)`(③ 아이템 평가 기록에서).
- [ ] 저항 합(영어·한국어, 모든 원소, 두 원소), 저항 고르기(PoB 우선).
- [ ] `GearStore` (`gear.json`): 설정, 현재 장비, 마지막으로 바뀐 부위와 그 전 장비, 마지막 동기화 결과. `apply()`가 바뀐 부위를 돌려준다.
- [ ] 테스트: 손으로 만든 PoB2 XML 고정 파일(희귀 반지·마법 장화·고유 육척봉·플라스크·부적·PlayerStat)과 그 코드.

### Task 3: 판단과 화면 값 (`gear_view.rs`, `tests/gear_view.rs`)

- [ ] 부위별: 판단(★ 핵심 아이템 · ✓ 맞아요 · △ 애매해요 · ✕ 바꾸세요 · 양손 무기 · 비어 있음), 이유 한 줄, 옵션 표(접두/접미, 등급), 빈 자리 칸, 이전 장비와 빠진 것.
- [ ] 저항 표(지금 값, 75%까지, 판단: ✓ 충분해요 · △ 거의 찼어요 · ✕ 가장 급해요 · ✕ 모자라요 · 나중에 챙겨요).
- [ ] 먼저 바꿀 곳 3개, 핵심 아이템 착용 수.
- [ ] AI 요청: `item_eval_request_detailed` 앞에 저항 값과 이전 장비 옵션만 더한다. 캐릭터 이름·빌드 코드가 없음을 테스트.

### Task 4: 알림 규칙 (`gear_sync.rs`, `tests/gear_sync.rs`)

- [ ] `Nudger::on_event(event, now, game_running, settings) -> Option<Nudge>`; 레벨 5, 마을·은신처(`*_town`, `Hideout*`), 10분 간격, 게임 꺼짐이면 없음, 동기화 뒤 초기화.

### Task 5: 새 화면 파일

- [ ] `src/shared/gear.ts`(+ `gear.test.ts`): 타입, 동기화 줄 문구, "지금 설정으로는" 문장, 상대 시간.
- [ ] `GearTab`, `gear/SyncBar`, `gear/SlotGrid`, `gear/SidePanel`, `gear/ResistTable`, `gear/GearSyncSettings`, `gear/gear.css`, `src/overlay/GearToast.tsx`.

### Task 6: 공유 파일 연결 (다른 세션이 끝난 뒤)

- [ ] `src-tauri/src/gear.rs` 명령 등록(`main.rs`), 파일 지켜보기 스레드, `watch.rs`의 로그 이벤트에서 알림, 오버레이 `App.tsx`에 토스트, 동반 창 `App.tsx`에 "내 장비" 탭(세 번째), `SettingsTab.tsx`에 "장비 동기화" 절, 파일 고르기용 `tauri-plugin-dialog`.
- [ ] ③ "내 장비로 저장": 아이템 평가 탭 기록에서 부를 수 있는 명령 `gear_save_item`. 버튼은 아이템 평가 세션 파일이라 그 세션이 끝난 뒤 붙이거나 보고에 남긴다.

### Task 7: 확인

- [ ] `npx tsc --noEmit`, `npx vitest run`, `npm run build`, `cargo test --workspace`, `cargo clippy --workspace --all-targets`.
- [ ] 브라우저 스텁(localhost:1420 `companion.html`, `window.__TAURI_INTERNALS__.invoke` 흉내)으로 탭·리뷰·설정·동기화 줄 다섯 상태를 눌러 본다.
