# 게임 확인 목록 (Task G)

카카오 한국어 클라이언트에서 직접 확인해야 하는 것들이에요. 확인 전까지 앱은 아래처럼 동작해요.

## 로그 (`logs\KakaoClient.txt`)

| 줄 | 지금 상태 | 확인 방법 |
|---|---|---|
| 지역 이동 `Generating level N area "…"` | 언어와 상관없이 같은 형식이라 인식해요 | 지역을 한 번 이동 |
| 레벨업 `: 이름 (직업)의 레벨이 N이(가) 되었습니다` | 게임의 한국어 문구(exiled-exchange-2 `ko/client_strings.js`의 `LOG_LEVEL_UP`)로 인식해요. 실제 줄로는 아직 확인 못 했어요 | 레벨업 한 번 |
| 사망 | 한국어 문구를 몰라서 인식하지 못해요(영어 `has been slain.`만 인식) | 한 번 사망 |

확인한 줄은 `crates/coach-core/tests/fixtures/kakao/client-sample.txt`에 넣고(캐릭터 이름은 `TestChar`로 바꾸기), `tests/log.rs`의 `parses_korean_sample` 테스트의 `#[ignore]`를 지워요. 한국어 사망 줄은 `src/log.rs`의 `PATTERNS` 표에 `("ko", Kind::Death, …)` 한 줄로 더해요.

**한국어 레벨업 줄이 끝내 안 나오면(설계 4.3 #2의 대안):** 레벨은 앱에서 직접 입력하고, 레벨에 따라 바뀌는 카드는 입력한 레벨로 계산해요. **사망 줄이 안 나오면:** 사망 카드를 빼요.

## 나머지

- Build Planner에서 `AI코치 - …` 가이드가 보이는지(파일을 게임이 켜진 채로 바꿔도 다시 읽는지)
- 아이템 복사(Ctrl+C) 글 형식: `crates/coach-core/tests/fixtures/kakao/`에 한국어 장비 몇 개
- 앱 단축키(F2·F3)가 게임 키와 겹치지 않는지
