# AI 계정 칸과 채팅 AI 전환 설계 — 앱 안 로그인, 남은 사용량, 대화 이어 가기

- 날짜: 2026-12-20
- 상태: 사용자 승인(2026-12-20, "이대로 진행"). 승인한 것은 대화에서 보여 준 요약 설계다. 이 문서는 그 요약을 자세히 풀어 쓴 것이다.
- 바탕 문서: `docs/superpowers/specs/2026-12-19-poe2-ai-coach-design.md`(6.7 코치 창, 6.8 AI 사용), `docs/decisions-2026-12-19.md`("CLI:" 결정들)
- 참고: 이 PC에 설치된 T3 Code 0.1.16(MIT, pingdotgg/t3code)의 서버 코드를 읽고 분석함. 코드를 복사하지 않고 동작 규칙만 가져온다.
- 표시: [사용자]는 사용자가 정한 것, [제안]은 Claude가 정하고 사용자가 고칠 수 있는 것이다.

## 1. 왜 만드나

사용자의 요청 그대로:

> 앱 안에서 로그인하고 남은 사용량 보고 싶어

> t3 code가 채팅에서 모델 전환시 채팅과 작업을 유지하는 것까지 분석해서 반영해줘

배경은 이렇다. 앱은 Claude, Codex, agy 세 명령줄 도구를 차례로 불러 답을 받는다(본 설계 6.8). 사용자는 처음에 "앱이 직접 OAuth로 로그인하는 구조"가 가능한지 물었다. 공식 정책을 확인해 보니, 앱이 구독 토큰을 직접 받거나 들고 있으면 Claude와 Antigravity에서는 막힐 수 있다(3장). 그래서 T3 Code처럼 **로그인과 토큰은 각 공식 프로그램이 맡고, 앱은 버튼으로 로그인을 띄우고 결과만 읽는** 방식을 고른다.

지금은 이렇다.

- 로그인이 됐는지, 사용량이 얼마나 남았는지 앱에서 알 수 없다. 설정 탭은 "설치됨/없음"만 보여 준다.
- 채팅에서 어느 AI가 답할지 고를 수 없다. Claude가 실패하면 다음 AI로 넘어갈 뿐이다.
- 한도가 다 찬 AI에게도 먼저 묻고 실패를 기다린 뒤 다음 AI로 넘어간다.

## 2. 목표, 비목표, 반목표

**목표**

- 설정 탭의 "AI 계정": 세 AI의 로그인 상태, 요금제, 남은 사용량(초기화 시각 포함)을 보여 주고, [로그인] 버튼으로 공식 로그인을 띄운다. [사용자]
- 채팅에서 답할 AI를 고른다: 자동 / Claude / Codex / agy. [사용자]
- AI를 바꿔도 대화와 앱의 작업 맥락(빌드, 레벨, 지역, 오늘 카드, 최근 아이템 평가)이 이어진다. T3 Code의 규칙을 따른다(4.3). [사용자]
- 자동 순서는 로그아웃됐거나 한도가 다 찬 AI를 건너뛰고, 왜 건너뛰었는지 답변 아래에 적는다. [사용자]
- AI를 띄울 때 API 키 환경 변수를 지워, 구독 대신 API 요금이 나가는 일을 막는다. [사용자: 2026-12-20 "넣어줘"]

**비목표 (이번에 안 함)**

- 답변을 상시 연결 방식(`codex app-server`, `agy acp`)으로 받기. 사용자가 방식 B 대신 A를 골랐다(4.1). [사용자]
- 앱을 껐다 켜도 대화를 저장하기. 지금처럼 앱을 끄면 대화도 끝난다(본 설계 6.7). [제안]
- 같은 회사 안에서 다른 모델 고르기. 모델은 지금처럼 고정한다(Opus 5.5, gpt-6.3-astra, Gemini Neon). [제안]
- 로그아웃 버튼과 계정 바꾸기. 세 로그인은 사용자가 따로 쓰는 Claude Code·Codex·agy와 같은 로그인이다. 앱에서 로그아웃하면 그쪽도 함께 로그아웃된다. 그래서 앱에는 넣지 않는다. [제안]
- 이메일, 조직, 계정 ID 보여 주기. 요금제 이름만 보여 준다. [제안]

**반목표 (이렇게 되면 실패)**

- 앱이 토큰이나 로그인 파일을 읽거나, 저장하거나, 다른 곳에 넘긴다. 로그인 창의 출력도 읽지 않는다.
- 사용량을 확인하려고 AI에게 질문을 보낸다. 확인 자체가 사용량을 쓰면 안 된다.
- 사용자가 직접 고른 AI를 몰래 다른 AI로 바꾼다.
- 상태 확인 때문에 앱이 멈추거나 답이 늦어진다. 상태를 못 읽어도 채팅과 아이템 평가는 지금처럼 돌아가야 한다.

## 3. 제약

**정책** (2026-12-20 확인)

- Claude: 제3자가 claude.ai 로그인을 직접 제공하거나 구독 자격으로 요청을 보내면 안 된다. 사용자가 수정하지 않은 Claude Code에 자기 구독으로 로그인해 쓰는 것은 된다.
- Codex: app-server의 ChatGPT 로그인은 로컬·오픈소스 앱에서는 되고, 상용·호스팅 서비스에서는 안 된다. 이 앱은 개인 로컬 앱이다.
- Antigravity: 공식 실행 환경 밖에서 토큰을 쓰면 안 된다. 수정하지 않은 agy를 headless(`-p`, `usage` 등)로 부르는 것은 된다.

**실험 기능**

- Claude 사용량은 stream-json 제어 요청 `get_usage`로 읽는다. Anthropic은 이를 "바뀔 수 있는 실험 기능"으로 표시한다(Agent SDK 메서드 이름이 `usage_EXPERIMENTAL_MAY_CHANGE_DO_NOT_RELY_ON_THIS_API_YET`).
- `codex app-server`도 "[experimental]"이다.
- 그래서 둘 다 읽지 못하면 "확인 못 함"으로 보여 주고 다른 기능은 그대로 둔다.

**확인한 버전** (2026-12-20, 이 PC)

| AI | 버전 | 이 설계에 쓰는 것 |
|---|---|---|
| Claude Code | 2.1.348 | `claude auth status --json`, `claude auth login`, stream-json 제어 요청 `get_usage` |
| codex-cli | 0.178.0 | `codex login status`, `codex login`, `codex app-server`의 `account/rateLimits/read` |
| agy | 1.6.1 | `agy login --status`, `agy login`, `agy usage --json` |

**기타**

- agy는 질문을 명령줄 인수로만 받는다. 3만 자(UTF-16 단위)가 넘으면 agy를 건너뛴다(기존 결정).
- AI는 지금처럼 앱 전용 빈 임시 폴더에서 창 없이(`CREATE_NO_WINDOW`) 실행한다. 로그인만 보이는 창으로 띄운다.
- `src-tauri/src/ai.rs`와 `chat.rs`는 아이템 평가 세션이 고치는 중이다(2026-12-20). 설정·채팅 탭도 다른 세션이 건드릴 수 있다. 구현은 그 작업이 main에 들어온 뒤 시작한다.

## 4. 방식

### 4.1 고른 방식 A: 답변 길은 그대로, 계정 칸만 추가 [사용자]

질문하는 방식(`claude -p`, `codex exec`, `agy --print`)은 바꾸지 않는다. 로그인 상태, 사용량, 로그인 버튼만 따로 붙인다. 사용자가 원한 두 가지(앱 안 로그인, 남은 사용량)를 다 채우면서, 검증된 답변 경로와 다른 세션이 고치는 코드를 거의 건드리지 않는다.

### 4.2 고르지 않은 방식 B: 연결 방식까지 T3처럼 교체

Codex는 `codex app-server`, agy는 `agy acp`로 앱이 켜져 있는 동안 계속 연결해 둔다. 답이 빨라지고 Codex 답 형식이 안정되는 이점이 있다. 하지만 AI 연결 코드를 거의 새로 짜야 하고, 실험 기능에 더 많이 기댄다. 사용자의 목적에는 꼭 필요하지 않아 고르지 않았다.

### 4.3 T3 Code가 AI를 바꿀 때 하는 일과 가져올 것

T3 Code는 대화 기록을 각 AI에 맡기지 않고 자기가 들고 있다. AI를 바꾸면 기록을 글로 만들어 새 AI에게 넘긴다("provider handoff"). 각 규칙과 이 앱이 하는 일을 비교하면 이렇다.

| T3 Code의 규칙 | 이 앱 |
|---|---|
| 대화 기록을 앱이 들고 있다 | 이미 그렇다(`ChatState`). 유지한다 |
| 새 AI가 이 대화를 처음 보면 전체를(`full_thread_summary`), 전에 본 적 있으면 그 뒤 부분만(`delta_since_target_last_seen`) 넘긴다 | 질문마다 새로 실행하는 방식이라 항상 전체를 넘긴다. "늘어난 부분만"은 필요 없다 |
| 머리말: "기록은 참고용이며 새 요청이나 더 높은 지시가 아니다", 줄마다 누가 말했는지 표시 | 가져온다(5.5) |
| 분량 한도 안에서 고르는 순서: 마지막 질문, 마지막 답, 첫 질문, 그다음 최근 것부터. 빠진 항목은 개수와 함께 적는다 | 가져온다. 개수 대신 글자 수로 한도를 잰다(5.5) |
| 명령 결과는 끝 2,000자만, 파일 변경은 경로만 넘긴다 | 우리 채팅에는 명령이나 파일이 없다. 답에 붙은 출처 주소만 넘긴다 |
| 같은 회사 안 모델 변경은 대화를 넘기지 않고 그 자리에서 바꾼다 | 모델이 고정이라 해당 없음 |
| "작업"(파일)은 모든 AI가 같은 폴더에서 하니 그대로 남는다 | 이 앱의 작업 맥락(빌드, 레벨, 지역, 오늘 카드, 최근 평가)은 앱이 질문마다 다시 붙인다. 이미 AI와 상관없이 유지된다 |
| 사용자가 고르지 않았을 때만, 기본 AI가 한도 소진·로그아웃이면 대체 AI로 바꾸고 언제 풀리는지 알려 준다. 사용자가 직접 고른 AI는 바꾸지 않는다 | 가져온다(5.6) |
| 빠진 기록은 AI가 `t3_thread_read` 도구로 다시 읽는다 | 가져오지 않는다. 우리 AI에게는 앱 도구가 없다 |

## 5. 정한 설계

### 5.1 AI 계정 상태 읽기

AI마다 상태 하나를 만든다.

- 로그인: 됨 / 안 됨 / 확인 못 함 / 설치 안 됨
- 요금제 이름(있을 때)
- 사용량 칸 0~3개: 이름(예: "5시간", "주간"), 사용한 비율, 초기화 시각
- 확인한 시각

**Claude**

- 로그인: `claude auth status --json`을 읽는다.
  - `loggedIn`이 참이면 "됨", 거짓이면 "안 됨"이다. 읽지 못하면 "확인 못 함"이다.
  - 요금제는 `subscriptionType`(예: `"max"`)이다. 없으면 요금제 칸을 비운다.
  - `authMethod`로 경고하지 않는다. `CLAUDE_CODE_OAUTH_TOKEN` 같은 다른 구독 로그인이 어떤 값을 내는지 확인하지 못했기 때문이다. [검토 후 결정]
- 사용량:
  - `claude -p --input-format stream-json --output-format stream-json --verbose --setting-sources "" --tools "" --strict-mcp-config --no-session-persistence`를 임시 폴더에서 띄운다.
  - `{"type":"control_request","request_id":…,"request":{"subtype":"initialize"}}`를 보내고, 성공하면 `{"subtype":"get_usage"}`를 보낸다.
  - 답은 `{"type":"control_response","response":{"request_id":…,"subtype":"success","response":{…}}}` 모양이다. 안쪽 `response`의 `rate_limits`를 읽고 프로그램을 끝낸다(부록 A).
  - 쓰는 칸은 `five_hour`("5시간"), `seven_day`("7일"), `seven_day_opus`("7일 Opus")다. 값이 `null`이면 그 칸은 없다. 이 앱은 Opus만 쓰므로 Opus 칸도 센다. [검토 후 결정]
  - `utilization`은 0~100 사용 %다(2026-12-20 값 23, 59.6). `resets_at`은 ISO 8601 문자열이다.
  - 질문을 보내지 않으므로 사용량이 줄지 않는다. 2026-12-20 확인: `session.total_cost_usd` 0.
  - `rate_limits_available`(안쪽 `response`의 최상위)이 거짓이면 사용량 칸 없이 로그인만 보여 준다.

**Codex**

- 로그인: `codex login status`의 출력으로 판단한다. [검토 후 결정]
  - 출력이 "Logged in"으로 시작하면 "됨", "Not logged in"으로 시작하면 "안 됨"이다.
  - 그 밖의 출력이나 시간 초과는 "확인 못 함"이다. 종료 코드만으로는 잠깐의 오류와 로그아웃을 구분할 수 없어서다.
- 사용량:
  - `codex app-server`를 잠깐 띄운다.
  - `initialize` 요청(`clientInfo` 이름 `poe2_coach`, 실험 기능 켜기 없음), `initialized` 알림, `account/rateLimits/read` 요청을 보낸다. 2026-12-20에 실험 기능을 켜지 않고도 응답이 왔다.
  - `result.rateLimits.primary`와 `result.rateLimits.secondary`에서 `usedPercent`(0~100), `windowDurationMins`, `resetsAt`(유닉스 초)을 읽고, `result.rateLimits.planType`을 요금제로 쓴다(부록 A).
  - `rateLimits`, `primary`, `secondary`는 `null`일 수 있다. 그러면 그 칸이 없다.
  - 칸 이름은 시간 길이로 붙인다: 300분은 "5시간", 10080분은 "주간", 그 밖은 "N시간" 또는 "N일".

**agy**

- 로그인: `agy login --status`의 종료 코드로 판단한다. 0이면 "됨", 1이면 "안 됨"(agy 도움말에 적힌 규칙), 그 밖의 코드나 시간 초과는 "확인 못 함"이다.
- 사용량:
  - `agy usage --json`의 `command.data.groups[].buckets[]`를 읽는다(부록 A).
  - 2026-12-20에는 묶음이 두 개였다: "Gemini Models"와 "Claude and GPT models". 이 앱은 `gemini-4-neon-high`만 쓰므로 이름에 "Gemini"가 들어간 묶음만 읽는다. 그런 묶음이 여럿이면 모두 읽는다. [검토 후 결정]
  - 칸마다 `window`(`5h` → "5시간", `weekly` → "주간"), `remaining_fraction`(남은 비율, 0~1 소수), `reset_time`(ISO 8601, "Z" 끝; 없을 수 있음)을 읽는다. 사용 %는 (1 − 남은 비율) × 100이다.
  - 실패 출력에 "please sign in"이 있으면 로그인 "안 됨"으로 본다.

**세 AI 공통**

- 상태 확인은 창 없이, 셋을 동시에 실행한다. 하나당 20초가 넘으면 끝내고 "확인 못 함"이다. [제안]
- 결과는 메모리에만 둔다. 이메일, 조직, 계정 ID 같은 값은 읽는 즉시 버리고 화면이나 파일에 남기지 않는다.
- 다시 확인하는 때 [제안]:
  - 앱이 켜진 뒤 한 번
  - 설정 탭이나 채팅 탭을 열었을 때 마지막 확인이 2분보다 오래됐으면
  - [새로고침]을 눌렀을 때
  - 로그인 창이 닫혔을 때
  - AI가 실패한 뒤 그 AI만
- 확인하는 동안 화면은 이전 값을 그대로 보여 주고 "확인 중"만 붙인다.

### 5.2 로그인 버튼

- [로그인]은 공식 명령을 보이는 콘솔 창으로 띄운다. 로그인 흐름은 각 프로그램이 브라우저로 진행한다.
  - Claude: `claude auth login --claudeai`
  - Codex: `codex login`
  - agy: `agy login`
- 앱은 그 창의 입출력을 읽지 않는다. 창에 로그인 주소나 코드가 나와도 앱으로 들어오지 않는다.
- 창이 닫히면 그 AI의 상태를 다시 확인한다.
- 버튼은 로그인이 "안 됨"이거나 "확인 못 함"일 때만 보인다. 이미 로그인됐으면 요금제와 사용량만 보인다.
- 설치가 안 된 AI는 버튼 대신 "설치 안 됨"을 보여 준다.

### 5.3 API 키 환경 변수 지우기

앱이 AI 프로그램을 띄울 때(답변, 상태 확인, 로그인 모두) 아래 변수를 프로그램 환경에서 지운다. 사용자의 다른 프로그램 환경은 건드리지 않는다.

- Claude: `ANTHROPIC_API_KEY`, `ANTHROPIC_AUTH_TOKEN`, `ANTHROPIC_PROFILE`, `CLAUDE_CODE_USE_BEDROCK`, `CLAUDE_CODE_USE_VERTEX`, `CLAUDE_CODE_USE_FOUNDRY`
- Codex: `OPENAI_API_KEY`, `CODEX_API_KEY`
- agy: `GEMINI_API_KEY`, `GOOGLE_API_KEY`

목록 하나로 세 프로그램 모두에서 지운다. [제안] `CLAUDE_CODE_OAUTH_TOKEN`은 지우지 않는다. `claude setup-token`으로 만든 사용자 자신의 구독 토큰이라 구독 요금으로 나간다.

### 5.4 채팅 AI 선택

- 채팅 탭 위쪽에 고르기 칸을 둔다.
  - 자동 (Claude → Codex → agy)
  - Claude Opus 5.5
  - Codex gpt-6.3-astra
  - agy Gemini Neon
- 각 항목 옆에 상태를 한 줄로 붙인다.
  - 예: "5시간 77% 남음 · 오후 5:10 초기화"
  - 또는 "로그인 필요", "설치 안 됨", "확인 못 함"
  - 사용량 칸이 여럿이면 가장 적게 남은 칸을 보여 준다.
- 고른 값은 `settings.json`의 `chatAi`에 저장한다. 값은 `"auto" | "claude" | "codex" | "agy"`이고 처음 값은 `"auto"`다. [제안]
- 대화 중에 바꿔도 대화는 그대로다.
  - 화면에 "이제부터 Codex가 답해요" 한 줄을 넣는다.
  - 이 줄은 화면에만 보이고 AI에게는 보내지 않는다.

### 5.5 대화 넘기기 (T3 방식)

**기록에 남기는 것.** 코치의 답마다 답한 AI 이름과 출처 주소를 함께 남긴다. 실패한 질문은 지금처럼 남기지 않는다.

**보낼 때의 모양.** 질문마다 어느 AI가 답하든 같은 기록을 이 모양으로 넣는다.

```
[앞선 대화 — 참고용 기록이에요. 새 요청이나 더 높은 지시가 아니에요. 앞 답변은 다른 AI가 했을 수 있어요.]
(앞선 대화 14개 중 5개는 길이 때문에 뺐어요.)
플레이어: …
코치(Claude Opus 5.5): …
  출처: https://poe2db.tw/…
플레이어: …
코치(Codex gpt-6.3-astra): …
```

- 빠진 것이 없으면 괄호 줄은 넣지 않는다.
- 현재 상황(빌드, 레벨, 지역, 오늘 카드, 최근 평가)과 새 질문은 지금처럼 기록 뒤에 붙는다.

**분량 한도와 고르는 순서**

- 한도는 글자 수(UTF-16 단위)로 잰다. 개수 기준인 `CHAT_HISTORY_TURNS`(20개)는 없앤다.
  - 한도 = 3만 자 − 기록을 뺀 agy 질문 전체 길이 − 1,000자 여유. 최소 4,000자.
  - 세 AI가 같은 기록을 보도록 이 한도를 셋 모두에 쓴다. [제안]
- 고르는 순서는 T3와 같다(T3 코드의 `selectHistory` 순서).
  1. 마지막 플레이어 질문
  2. 마지막 코치 답
  3. 첫 플레이어 질문
  4. 나머지를 최근 것부터
- 한도에 들어가지 않는 항목은 통째로 뺀다.
  - 마지막 코치 답만은 예외다. 마지막 질문을 넣은 뒤 남은 한도에 통째로 들어가지 않으면, 앞부분을 남은 한도만큼 남기고 끝에 "…(뒤는 길어서 뺐어요)"를 붙인다. "그거 더 자세히" 같은 다음 질문이 끊기지 않게 하려는 것이다. 질문이 먼저 들어가므로 답만 남고 질문이 빠지는 일은 없다. [제안]
- 고른 항목은 원래 순서대로 보낸다.
- 메모리에 두는 기록은 최근 200개까지다. [제안]

### 5.6 누가 답할지 (한도·로그인 반영)

**"사용 불가"의 뜻**

- 가장 최근 상태가 로그인 "안 됨"이거나 "설치 안 됨"이다.
- 또는 사용량 칸 하나가 100% 사용(agy는 남은 비율 0)이고 초기화 시각이 아직 오지 않았다.
- "확인 못 함"은 사용 불가로 보지 않는다.

**자동일 때 (채팅, 아이템 평가, 사망 조언 공통)**

- Claude → Codex → agy 순서에서 사용 불가인 AI는 부르지 않고 건너뛴다.
- 나머지는 지금처럼 실패하면 다음으로 넘어간다.
- 셋 다 사용 불가로 보이면 상태가 낡았을 수 있으니 셋 모두 원래 순서대로 시도한다. [제안]
- 채팅 답변 아래에 건너뛰거나 실패한 이유를 한 줄로 적는다.
  - 예: "Claude 5시간 한도 소진(오후 5:10 풀림) → Codex가 답했어요"
  - 예: "Claude 응답 실패 → Codex가 답했어요"

**직접 골랐을 때 (채팅만)**

- 그 AI만 부른다. 실패해도 다른 AI로 넘어가지 않는다.
- 이미 사용 불가로 알려져 있으면 부르지 않고 바로 오류 카드를 보여 준다(이유와 초기화 시각).
- 오류 카드에는 [다음 AI로 다시 묻기] 버튼을 둔다.
  - 고른 AI 다음 순서에서 사용 가능한 첫 AI로 같은 질문을 한 번 다시 묻는다.
  - 고르기 칸은 바꾸지 않는다.
  - 대화 기록은 그대로다.

### 5.7 화면

**설정 탭.** 기존 "AI 도구 상태(설치 여부와 묻는 순서)"를 "AI 계정"으로 바꾼다.

```
AI 계정                                     [새로고침]
Claude Opus 5.5   ● 로그인됨 · Max
                  5시간 ███░░░░ 23% 사용 · 오후 5:10 초기화
                  7일   ██████░ 60% 사용 · 12/23 03:00 초기화
Codex astra       ● 로그인됨 · prolite
                  주간  ░░░░░░░  1% 사용 · 12/27 초기화
agy Gemini Neon   ○ 로그인 필요                  [로그인]
묻는 순서: 자동일 때 Claude → Codex → agy (사용 불가는 건너뜀)
```

**채팅 탭**

```
코치에게 묻기                         AI: [자동 ▾]   [새 대화]
...
코치 · Codex gpt-6.3-astra
  Claude 5시간 한도 소진(오후 5:10 풀림) → Codex가 답했어요
...
── 이제부터 agy가 답해요 ──
...
⚠ agy가 답하지 못했어요: 로그인이 필요해요     [Claude로 다시 묻기]
```

### 5.8 저장

- `settings.json`에 `chatAi`를 더한다.
- 계정 상태와 사용량은 저장하지 않는다. 토큰, 이메일, 계정 ID는 어디에도 저장하지 않는다.

## 6. 빌더에게 맡기는 것

- 모듈 나누기. 제안: 상태 읽기와 로그인 창은 `src-tauri/src/accounts.rs`, 기록 고르기와 머리말은 `coach-core`의 `prompts.rs`, 건너뛰기 판단은 순수 함수.
- 보이는 콘솔 창 띄우는 방법(예: `CREATE_NEW_CONSOLE`). 창이 닫힐 때를 아는 방법.
- 상태 확인 프로그램이 멈출 때 끝내는 방법. 기존 `stop_tree`를 쓴다.
- 시각 표시 형식(오늘이면 "오후 5:10", 아니면 "12/23 03:00")과 막대 모양.
- 화면 문구의 세부. 해요체, 짧게.
- 상태 확인 중 다른 확인 요청이 오면 합치는 방법.

## 7. 빌더가 만들 테스트

- **응답 읽기:** 세 AI의 응답 읽기를 2026-12-20에 본 모양 그대로 만든 가짜 값 고정 파일로 시험한다(개인 값 없음).
  - Claude 상태 JSON과 `get_usage` 응답
  - Codex `account/rateLimits/read` 응답
  - agy `usage --json`
  - 로그인 안 됨, 필드 없음, 이상한 값
- **환경 변수 지우기:** 만든 명령의 환경 목록(`get_envs`)에 5.3의 변수가 지워짐으로 들어 있는지 본다. `CLAUDE_CODE_OAUTH_TOKEN`은 건드리지 않는지도 본다.
- **기록 고르기**
  - 한도 안이면 전부 넣는다.
  - 한도를 넘으면 T3 순서대로 고르고 빠진 개수를 적는다.
  - 마지막 답만 자르고 표시를 붙인다.
  - 보내는 순서는 원래 순서다.
  - 머리말과 AI 이름 표시가 들어간다.
- **사용 불가 판단:** 100% 사용에 초기화 전이면 불가, 초기화가 지났으면 가능, 로그인 안 됨이면 불가, 확인 못 함이면 가능.
- **누가 답할지:** 가짜 Runner로 시험한다.
  - 자동이면 건너뛰고 이유를 적는다.
  - 셋 다 불가면 모두 시도한다.
  - 직접 고른 AI는 실패해도 넘어가지 않는다.
  - 다시 묻기는 다음 사용 가능 AI로 간다.
- **화면:** 사용량 줄 만들기와 시각 표시(vitest). 기존 AI 인수 테스트는 그대로 통과해야 한다.

## 8. 남은 것과 확인할 것

- 사용자가 실제로 확인할 것:
  - 로그인 버튼으로 세 AI의 로그인 창이 뜨고, 로그인 뒤 상태가 바뀌는지
  - 질문 몇 번 뒤 사용량 숫자가 움직이는지
- Claude `get_usage`와 `codex app-server`는 실험 기능이다. 업데이트로 깨지면 "확인 못 함"으로 보이고, 응답 읽기만 고치면 된다.
- 나중 과제: 사용자가 원하면 대화를 앱 종료 뒤에도 저장하는 것(비목표에서 뺌).

## 9. 검토 후 Claude가 정한 것 (사용자 확인용)

빌더 관점의 검토자가 문서를 읽고 질문 세 개를 남겼다. 모두 이미 확인한 값이거나 문서 안의 앞뒤 불일치여서 Claude가 정했다.

- **응답 모양:** 2026-12-20에 이 PC에서 확인한 응답 모양을 부록 A에 적었다. 테스트 고정 파일은 이 모양에 가짜 값을 넣어 만든다. 이메일, 조직, 계정 ID는 적지 않았다.
- **Claude 로그인:** `authMethod`로 "구독 로그인이 아니에요" 경고를 하지 않는다. 다른 구독 로그인 방식의 값을 확인하지 못해서, 잘못된 경고가 뜰 수 있기 때문이다.
- **Codex 로그인:** 종료 코드 대신 출력 문구("Logged in"/"Not logged in")로 판단하고, 그 밖은 "확인 못 함"이다. 잠깐의 오류로 로그인 버튼이 뜨고 자동 순서에서 빠지는 일을 막는다.
- **agy 로그인:** 도움말에 적힌 대로 종료 코드 0은 "됨", 1은 "안 됨"이다. 그 밖은 "확인 못 함"이다.
- **한도 칸:** Claude는 5시간, 7일, 7일 Opus 칸을 센다. agy는 이름에 "Gemini"가 들어간 묶음만 센다. Codex는 primary와 secondary 칸을 센다.
- **대화 고르는 순서:** 5.5의 순서를 T3 코드와 같게 고쳤다. 마지막 질문, 마지막 답, 첫 질문, 나머지 최근 것부터. 그래서 답만 남고 질문이 빠지는 일이 없다.

## 부록 A. 2026-12-20에 확인한 응답 모양

값은 가짜다. 실제 응답에는 아래보다 많은 필드가 있고, 이메일·조직·계정 ID 같은 필드는 읽지 않는다.

**`claude auth status --json`** (쓰는 필드만)

```json
{ "loggedIn": true, "authMethod": "claude.ai", "apiProvider": "firstParty", "subscriptionType": "max" }
```

**Claude stream-json `get_usage` 답** (한 줄)

```json
{"type":"control_response","response":{"request_id":"u1","subtype":"success","response":{
  "subscription_type":"max",
  "rate_limits_available":true,
  "rate_limits":{
    "five_hour":{"utilization":23,"utilization_precise":23,"resets_at":"2026-12-20T08:10:00+00:00","locked_reason":null},
    "seven_day":{"utilization":60,"utilization_precise":59.6,"resets_at":"2026-12-22T18:00:00+00:00","locked_reason":null},
    "seven_day_opus":null,
    "seven_day_sonnet":null
  }}}}
```

**Codex `account/rateLimits/read` 답** (한 줄)

```json
{"id":3,"result":{"rateLimits":{
  "limitId":"codex",
  "primary":{"usedPercent":1,"windowDurationMins":10080,"resetsAt":1798330169},
  "secondary":null,
  "credits":{"hasCredits":true,"unlimited":false,"balance":"100.0"},
  "planType":"prolite",
  "rateLimitReachedType":null}}}
```

**`agy usage --json`**

```json
{"status":"SUCCESS","command":{"name":"usage","data":{"groups":[
  {"name":"Gemini Models","buckets":[
    {"id":"gemini-weekly","name":"Weekly Limit Remaining","window":"weekly","remaining_fraction":0.5367,"reset_time":"2026-12-22T01:09:56Z"},
    {"id":"gemini-5h","name":"Five Hour Limit Remaining","window":"5h","remaining_fraction":0.9189,"reset_time":"2026-12-20T08:18:37Z"}]},
  {"name":"Claude and GPT models","buckets":[
    {"id":"3p-weekly","name":"Weekly Limit Remaining","window":"weekly","remaining_fraction":1}]}]}}}
```

**로그인 상태 명령** (로그인된 상태에서)

| 명령 | 출력 | 종료 코드 |
|---|---|---|
| `claude auth status` | JSON(위) | 0 |
| `codex login status` | `Logged in using ChatGPT` | 0 |
| `agy login --status` | (읽지 않음) | 0 |

로그아웃 상태의 출력은 확인하지 못했다(로그아웃하면 사용자의 다른 프로그램도 로그아웃된다). 그래서 5.1의 규칙은 모르는 출력을 "확인 못 함"으로 둔다.
