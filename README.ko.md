<div align="center">

# POE2 AI 코치 (POE2 AI Coach)

**패스 오브 엑자일 2(Path of Exile 2)를 위한 한·영 지원 데스크톱 보조 앱 및 인게임 투명 오버레이**

<p>
  <a href="./README.md">English</a> · <strong>한국어</strong>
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

**POE2 AI 코치**는 1막부터 엔드게임까지 선택한 공략 빌드를 게임 화면을 벗어나지 않고 따라갈 수 있도록 돕는 데스크톱 코치 앱입니다. 게임 로그를 로컬에서 읽어 레벨업·젬·패시브 목표를 안내하고, `Ctrl+Alt+C`로 복사한 아이템의 등급·오브 확률을 계산해 주며, 내 장비와의 비교 및 인게임 Build Planner(`.build`) 내보내기를 지원합니다.

> **안전성 및 개인정보 보호 원칙**
> - **게임 메모리 읽기, 화면 캡처, 자동 입력 없음.** 게임 로그 파일(`KakaoClient.txt` / `Client.txt`), 게임 창 위치, 그리고 단축키를 누른 순간의 클립보드만 한 번 읽습니다.
> - **API 키 미저장 · 추가 API 과금 방지.** AI 기능은 이미 로그인된 로컬 CLI 도구(`Claude Code`, `Codex`, `agy`)를 빈 임시 폴더에서 실행하며 API 키 환경변수를 제거하고 호출합니다.
> - **로컬 우선 처리.** 캐릭터 이름, 계정 정보, 빌드 코드 원문은 내 PC에만 저장되며 AI로 전송하지 않습니다.

---

## 주요 기능

- **한국어 / English 실시간 전환** — 앱 상단 바의 국가 아이콘 언어 선택기 또는 설정 탭에서 즉시 언어를 전환할 수 있습니다. 보조 창, 인게임 오버레이, 시스템 트레이, AI 프롬프트, 에이전트 안내 파일이 모두 연동되며, 카카오(`KakaoClient.txt`)와 글로벌(`Client.txt`) 클라이언트를 모두 지원합니다.
- **멀티 캐릭터 관리** — 전용 **캐릭터 선택** 화면(공식 직업 아트워크 기반 카드 보기 & 나란히 비교 표), 캐릭터별 빌드·장비·PoB `.xml` 자동 탐색 및 확인·대화 기록 분리 저장, 게임 로그 기반 자동 전환 및 짧은 인게임 전환 알림, 캐릭터 보관·복원 기능을 제공합니다.
- **빌드 가이드 & 인게임 `.build` 내보내기** — AI 에이전트가 조사한 빌드 계획 파일(`poe2-coach/build-plan@2`)을 공식 게임 데이터와 대조해 검증하고, `문서\My Games\Path of Exile 2\BuildPlanner\`에 게임 내 가이드로 바로 내보낼 수 있습니다. PoB2 코드를 복사해 Solved Exile에서 바로 열 수도 있습니다.
- **인터랙티브 패시브 로드맵** — GGG 공식 패시브 트리 데이터를 기반으로 **비교(슬라이더)**, **겹쳐 보기**, **내 트리**, **추천 트리** 보기를 제공합니다. 순서 배지, **도전과제**, **스킬 젬** 해금 트랙, **진행 순서** 화면을 포함하며, PoB2 코드/`.xml` 및 게임 로그의 실시간 패시브 할당 기록과 연동됩니다.
- **2단계 아이템 평가 & 실시간 장비 비교**
  - **빠른 평가** *(로컬 즉시 계산 · AI 호출 없음)*: 빌드 핵심 아이템 및 고등급 옵션에 `★ 강력 추천`을 표시하고, 상위 3개 핵심 옵션과 기초 오브(`진화의 오브` / `확장의 오브`) 추천 여부를 바로 알려 줍니다.
  - **상세 평가** *(앱 확률 계산 + AI 판단)*: 모든 옵션의 접두·접미·등급(현재/최고 등급), 커뮤니티 가중치 기반 오브 적중 확률, 모든 옵션을 인식하고 개수를 확인할 수 있을 때의 카오스·소멸 오브 제거 확률, 그리고 AI의 제작·교체 의견을 제공합니다.
  - **자동 장비 비교**: 같은 부위의 **내 장비**와 자동으로 옵션 변화를 비교하며, 카드가 열린 상태에서 다른 장비를 복사해 `Ctrl+F2`를 누르면 해당 카드에서만 임시 기준과 비교할 수 있습니다.
- **내 장비 & 저항 대시보드** — 10개 장비 부위를 캐릭터 창 형태로 표시하고, PoB2 코드 · `.xml` 파일 감시 · 개별 아이템 저장으로 동기화합니다. 75% 원소 저항 기준 충족 여부, 가장 급한 저항과 먼저 바꿀 부위, 레벨/마을·은신처 재동기화 알림, 부위별 캐시된 AI 리뷰를 제공합니다.
- **클릭 투과 인게임 오버레이 & 젬 가이드** — 게임 위에 클릭을 방해하지 않는 투명 오버레이(또는 Windows 알림)로 레벨업, 3레벨 앞선 젬 해금 가이드(단축키 체크/취소 지원), 새 막 진입, 반복 사망 조언을 띄워 줍니다.
- **코치에게 묻기 (AI 채팅)** — 현재 빌드 단계, 레벨·지역, 오늘의 진행 기록, 최근 아이템 평가, 오브 규칙표를 참고해 답변하며, 로컬 대화 기록 저장과 POE2 자료 사이트 한정 웹 검색을 지원합니다.

---

## 기본 단축키

단축키는 **Path of Exile 2 창이 활성화된 동안에만 등록**되며, 다른 창으로 전환하면 자동으로 해제됩니다. 모든 키는 **설정** 탭에서 변경할 수 있습니다.

| 기능 | 기본 키 | 동작 |
|---|---|---|
| 아이템 평가 | `F2` | 아이템에 마우스를 올리고 `Ctrl+Alt+C` 후 `F2`로 평가 (열린 카드 닫기 / 새로 복사한 아이템 즉시 평가) |
| 1회 상세 평가 | `Shift+F2` | 빠른 평가 카드에서 같은 아이템을 AI로 이어서 평가 (카드가 없으면 복사한 아이템을 상세 평가) |
| 비교 기준 전환 | `Ctrl+F2` | 다른 장비를 복사한 뒤 누르면 이 카드에서만 비교 기준 변경 (다시 누르면 내 장비로 복귀) |
| 육성·젬 가이드 열기/닫기 | `F3` | 현재 레벨의 젬 및 패시브 목표 가이드 표시/닫기 |
| 다음 젬 선택 | `Shift+F3` | 펼쳐진 젬 가이드에서 다음 목표 선택 (닫혀 있으면 가이드 열기) |
| 젬 끼움 표시 | `Ctrl+F3` | 크게 보이는 젬 하나를 끼운 것으로 표시하고 다음 젬으로 이동 (직후 `Shift+F3`으로 되돌리기) |
| 오버레이 보이기/숨기기 | `F4` | 오버레이 카드 숨기기 (작은 ‘오버레이 숨김’ 칩과 놓친 알림 수 유지) |

> **Windows 관리자 권한 참고:** 카카오 런처 등으로 게임이 관리자 권한으로 실행된 경우, 일반 권한 앱은 게임 내 전역 단축키를 받지 못할 수 있습니다. 릴리스 빌드는 관리자 권한 매니페스트를 포함하며, 일반 권한 실행 중에는 **아이템 평가** 탭의 **클립보드 빠른 평가** 버튼을 사용할 수 있습니다.

---

## AI 도구 연동 (선택)

빠른 평가, 패시브 로드맵, 게임 내 가이드 내보내기, 내 장비 로컬 판단은 **AI 도구 없이 100% 오프라인으로 동작**합니다. 상세 평가, 장비 AI 리뷰, 반복 사망 조언, 코치에게 묻기 기능을 쓰려면 아래 도구 중 하나 이상을 설치하고 로그인하세요.

1. **Claude Code** (`claude`) — `Claude Opus 5.5`
2. **OpenAI Codex CLI** (`codex`) — `gpt-6.3-astra`
3. **Antigravity CLI** (`agy`) — `Gemini Neon`

**자동** 모드에서는 `Claude → Codex → agy` 순서로 사용 가능한 AI에 질문하며, 미설치·로그아웃·한도 소진 상태인 AI는 자동으로 건너뜁니다. **설정 → AI 계정**에서 사용량을 소모하지 않고 로그인 및 남은 한도를 확인할 수 있습니다.

---

## 빌드 조사 워크플로 & CLI

앱을 실행하거나 `poe2-coach-cli init`을 실행하면 `%USERPROFILE%\POE2Coach\` 폴더에 에이전트용 안내 파일과 스키마가 자동 생성됩니다.

- `AGENTS.md` / `CLAUDE.md` — AI 코딩 에이전트가 빌드를 조사해 올바른 계획 파일을 작성하기 위한 규칙
- `build-plan.schema.json` — 빌드 계획 JSON 스키마 (`poe2-coach/build-plan@2`)
- `example-plan.json` — 형식 예시 파일
- `builds\` — 검증된 `*.json` 빌드 파일을 저장하는 폴더 (앱이 실시간으로 감시)

### CLI 명령어 (`poe2-coach-cli`)

```bash
poe2-coach-cli [--lang ko|en] validate <파일>              # 빌드 계획 파일 검사 (오류 시 종료 코드 1)
poe2-coach-cli [--lang ko|en] find <이름>                  # 패시브 노드·젬 ID 찾기
poe2-coach-cli [--lang ko|en] find stat <옵션 문장>        # wanted_stats용 거래 옵션 번호 찾기
poe2-coach-cli [--lang ko|en] find item <이름>             # key_items용 고유 아이템·베이스 영어 이름 찾기
poe2-coach-cli [--lang ko|en] export <파일> [--dir <폴더>] # 인게임 Build Planner(.build) 파일 생성
poe2-coach-cli [--lang ko|en] init                         # %USERPROFILE%\POE2Coach 안내 파일 재생성
```

---

## 개발 환경 시작하기

### 사전 요구 사항

- **OS:** Windows 10 / 11 (오버레이 창 추적 및 DPI 계산에 Win32 API 사용)
- **Node.js:** 20 이상
- **Rust:** 1.94.1 이상 (`rustup`)
- **Tauri v2 Windows 빌드 도구:** Visual Studio C++ Build Tools 및 WebView2 런타임

### 설치 및 실행

```bash
# 프론트엔드 의존성 설치
npm install

# 개발 모드로 데스크톱 앱 실행 (Vite + Tauri)
npm run tauri dev

# 프론트엔드만 실행 (Tauri IPC 없는 브라우저 미리보기)
npm run dev
```

### 테스트 및 빌드

```bash
# TypeScript 검사 및 프론트엔드 빌드
npm run build

# 프론트엔드 단위 테스트 (Vitest)
npm test

# Rust 워크스페이스 전체 테스트 (coach-core, coach-cli, src-tauri)
cargo test --workspace

# 릴리스 CLI 빌드 및 src-tauri/binaries/ 복사
npm run cli

# Windows NSIS 설치 패키지 전체 빌드 (CLI + Tauri 앱)
npm run bundle
```

### 게임 데이터 갱신 (새 패치 대응)

게임 데이터는 로컬 스냅샷으로 포함되어 게임 중 외부 요청을 보내지 않습니다. 새 POE2 패치가 나오면 아래 스크립트로 갱신할 수 있습니다.

```bash
node tools/gen-data.mjs   # 패시브, 젬, 전직 데이터
node tools/gen-mods.mjs   # 베이스, 고유 아이템, 옵션 및 가중치 데이터
node tools/gen-tree.mjs   # 패시브 트리 좌표 및 스프라이트 이미지
node tools/gen-icons.mjs  # 아이템·젬 CDN 이미지 매핑
```

---

## 프로젝트 구조

```text
poe2-coach/
├── src/                      # React 19 + TypeScript 프론트엔드
│   ├── companion/            # 메인 보조 창 (빌드 가이드, 패시브 로드맵, 내 장비, 진행 기록, 아이템 평가, 채팅, 설정)
│   ├── overlay/              # 클릭 투과 투명 인게임 오버레이 창
│   └── shared/               # Tauri IPC 래퍼, i18n, 포맷터, 트리·장비 모델
├── src-tauri/                # Tauri v2 데스크톱 백엔드 (Win32 오버레이, 단축키, 로그 감시, AI 실행기, 트레이)
├── crates/
│   ├── coach-core/           # 핵심 라이브러리 (아이템/로그/PoB 파서, 옵션 확률, 판단, 장비 뷰, 프롬프트, .build 생성)
│   └── coach-cli/            # 빌드 조사 에이전트용 CLI 검사기·내보내기 도구
├── public/                   # 내장 패시브 트리 이미지 및 아이콘 테이블
├── tools/                    # 패치 데이터 갱신 및 CLI 번들링 스크립트
└── docs/                     # 설계 문서, 번역 카탈로그(docs/i18n/), 아키텍처 기록
```

---

## 데이터 출처 및 저작권 표시

이 프로젝트는 비공식 팬메이드 커뮤니티 도구이며 Grinding Gear Games와 제휴하거나 공식 승인된 앱이 아닙니다. ("This product isn't affiliated with or endorsed by Grinding Gear Games in any way.")

- **패시브 스킬 트리 데이터 및 스프라이트:** [grindinggear/poe2-skilltree-export](https://github.com/grindinggear/poe2-skilltree-export) 및 GGG CDN (`web.poecdn.com`)
- **젬·베이스·옵션 정의 데이터:** [PathOfBuildingCommunity/PathOfBuilding-PoE2](https://github.com/PathOfBuildingCommunity/PathOfBuilding-PoE2) (MIT)
- **아이템·옵션 현지화 및 아이콘 매핑:** [Kvan7/Exiled-Exchange-2](https://github.com/Kvan7/Exiled-Exchange-2) (MIT)
- **옵션 가중치 데이터:** [poe2db.tw](https://poe2db.tw/us/weightings) 커뮤니티 가중치 (Krakenbul 추정, **CC BY-NC-SA 3.0** — 비상업적 개인 용도 한정)

---

## 기여 및 보안

- 기여를 환영합니다! 개발 환경, 번역 규칙, 테스트 방법은 [CONTRIBUTING.md](./CONTRIBUTING.md)를 참고해 주세요.
- 보안 및 개인정보 관련 제보는 [SECURITY.md](./SECURITY.md)를 확인해 주세요.

---

## 라이선스

소스 코드는 **[MIT License](./LICENSE)**에 따라 배포됩니다.

저장소에 포함된 서드파티 게임 데이터와 에셋은 각 원저작자의 라이선스를 따릅니다. 자세한 내용은 [THIRD_PARTY_NOTICES.md](./THIRD_PARTY_NOTICES.md)를 참고해 주세요(특히 `crates/coach-core/data/mods.json`의 `poe2db.tw` 옵션 가중치는 **CC BY-NC-SA 3.0** 비상업적 라이선스가 적용됩니다). 상세 출처 기록은 [`crates/coach-core/data/SOURCES.md`](./crates/coach-core/data/SOURCES.md), [`public/tree/SOURCES.md`](./public/tree/SOURCES.md), [`public/icons/SOURCES.md`](./public/icons/SOURCES.md)에서 확인할 수 있습니다.
