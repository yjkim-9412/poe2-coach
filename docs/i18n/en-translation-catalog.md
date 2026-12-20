# POE2 AI Coach — Complete English Localization Catalog

> **Scope:** Full audit of all **76 source files** (1,371 non-test, non-comment Korean lines) plus 3 static data/schema files (`orbs.json`, `example-plan.json`, `build-plan.schema.json`).
>
> **Ready-to-use translation files:**
> - Frontend locale JSON: [frontend.en.json](./locales/frontend.en.json)
> - Backend / Core / CLI locale JSON: [backend.en.json](./locales/backend.en.json)
> - AI Prompts & Agent Guide: [prompts.en.md](./prompts/prompts.en.md)
> - Static Data & Schema: [orbs.en.json](./data/orbs.en.json), [example-plan.en.json](./data/example-plan.en.json), [build-plan.schema.en.json](./data/build-plan.schema.en.json)

---

## 1. POE2 Official Terminology & Tone Glossary

Using official Grinding Gear Games (GGG) Path of Exile 2 English spelling (British English where GGG uses it: `Armour`, `Sceptre`, `Randomises`, `Jewel`, `Quarterstaff`, `Focus`):

| Korean | English (Standardized) | Usage / Notes |
|---|---|---|
| POE2 AI 코치 / AI 코치 | POE2 AI Coach / AI Coach | App & tray title, overlay header |
| 빌드 가이드 | Build Guide | Main tab |
| 패시브 로드맵 | Passive Roadmap | Main tab |
| 내 장비 | My Gear | Main tab |
| 진행 기록 | Progress | Main tab |
| 아이템 평가 | Item Evaluation (Overlay: `Item Eval`) | Main tab & overlay card kind |
| 코치에게 묻기 | Ask Coach | Main tab |
| 설정 | Settings | Main tab |
| 빠른 평가 / 상세 평가 | Quick Eval / Detailed Eval | Mode badges & settings |
| ★ 강력 추천 | ★ Strong Pick | Matches codebase term (`strong`) |
| ★ 핵심 아이템 | ★ Key Item | Build plan `key_items` |
| 맞음 / 애매함 / 안 맞음 | Good Fit / Maybe / Poor Fit | Detailed verdict (`Fit`) |
| ✓ 쓸 만해요 / △ 애매해요 / ✕ 패스해요 | ✓ Usable / △ Maybe / ✕ Skip | Quick verdict |
| 교체 추천 / 기준 유지(장착 유지) / 판단 보류 | Equip New / Keep Current / Undecided | Gear comparison `swap.choice` |
| ✓ 사용 추천 / ✕ 사용 비추천 | ✓ Use / ✕ Skip | Per-orb verdict |
| 접두(접두어) / 접미(접미어) / 고정(기본) | Prefix / Suffix / Implicit | Item affix types |
| 일반 / 마법 / 희귀 / 고유 | Normal / Magic / Rare / Unique | Item rarities |
| 타락 / 퀄리티 / 아이템 레벨 / 등급 | Corrupted / Quality / Item Level (`iLv.`) / Tier | Item metadata |
| 무기 / 보조 무기(보조) / 투구 / 갑옷 / 장갑 / 장화(신발) / 허리띠 / 목걸이 / 반지 1·2 / 반지 왼쪽·오른쪽 | Weapon / Off-hand / Helmet / Body Armour / Gloves / Boots / Belt / Amulet / Ring 1·2 / Left Ring·Right Ring | Gear slots |
| 플라스크 / 부적 | Flask / Charm | Non-evaluated slots |
| 화염 / 냉기 / 번개 / 카오스 | Fire / Cold / Lightning / Chaos | Resistance elements |
| ✓ 충분해요 / △ 거의 찼어요 / ✕ 모자라요 / ✕ 가장 급해요 / 나중에 챙겨요 | ✓ Capped / △ Almost Capped / ✕ Low / ✕ Urgent / Later | Resistance status |
| 스킬 젬 / 보조 젬 / 정신력 / 미가공 젬 | Skill Gem / Support Gem / Spirit / Uncut Gem | Gem system |
| 1막 / 막간 1 / 엔드게임 | Act 1 / Interlude 1 / Endgame | Campaign progression |
| pob.co.kr (카카오 로그인) | Path of Building 2 or Solved Exile | Regional adaptation for global EN |
| ④ 카카오 계정 연결 | ④ Link POE Account | Regional adaptation for global EN |

---

## 2. Frontend Translation Table

### 2.1 HTML, App Shell & Common (`companion.html`, `overlay.html`, `App.tsx`, `common.tsx`, `format.ts`)

| Key | File | Korean Original | English Translation |
|---|---|---|---|
| `meta.companionTitle` | `companion.html:5` | POE2 AI 코치 | POE2 AI Coach |
| `meta.overlayTitle` | `overlay.html:5` | POE2 AI 코치 | POE2 AI Coach |
| `app.title` | `src/companion/App.tsx:31` | POE2 AI 코치 | POE2 AI Coach |
| `app.navAriaLabel` | `src/companion/App.tsx:40` | 메뉴 | Navigation |
| `app.tabs.build` | `src/companion/App.tsx:15` | 빌드 가이드 | Build Guide |
| `app.tabs.roadmap` | `src/companion/App.tsx:15` | 패시브 로드맵 | Passive Roadmap |
| `app.tabs.gear` | `src/companion/App.tsx:15` | 내 장비 | My Gear |
| `app.tabs.progress` | `src/companion/App.tsx:15` | 진행 기록 | Progress |
| `app.tabs.items` | `src/companion/App.tsx:15` | 아이템 평가 | Item Evaluation |
| `app.tabs.chat` | `src/companion/App.tsx:15` | 코치에게 묻기 | Ask Coach |
| `app.tabs.settings` | `src/companion/App.tsx:15` | 설정 | Settings |
| `app.chips.logConnected` | `src/companion/App.tsx:34` | 게임 로그 연결됨 | Game Log Connected |
| `app.chips.logDisconnected` | `src/companion/App.tsx:34` | 게임 로그 미연결 | Game Log Not Found |
| `app.chips.levelUnknown` | `src/companion/App.tsx:25` | 레벨 미확인 | Level Unknown |
| `app.languageSwitcher.ariaLabel` | `src/companion/App.tsx` (new) | 언어 선택 | Language |
| `app.languageSwitcher.ko` / `en` | `src/companion/App.tsx` (new) | 한국어 / English | 한국어 / English |
| `app.languageSwitcher.koTitle` / `enTitle` | `src/companion/App.tsx` (new) | 한국어로 전환 / 영어로 전환 | Switch to Korean (한국어) / Switch to English |
| `settings.languageLabel` | `src/companion/SettingsTab.tsx` (new) | 언어 | Language |
| `settings.languageNote` | `src/companion/SettingsTab.tsx` (new) | 화면, 오버레이, AI 답변, 에이전트 안내 파일의 언어를 바꿔요. | Changes the language of the app UI, in-game overlay, AI replies, and agent guide files. |
| `settings.languageSavedNotice` | `src/companion/SettingsTab.tsx` (new) | 언어를 한국어로 바꿨어요. | Language set to English. |
| `common.guideSentCopy` | `src/companion/common.tsx:114` | 기존 파일을 보존하고 별도 가이드로 보냈어요. | Kept the existing file and exported a separate guide. |
| `common.guideSent` | `src/companion/common.tsx:114` | 게임에 보냈어요. | Exported to game. |
| `common.guideNeedsRestart` | `src/companion/common.tsx:115` | · 게임을 다시 시작하면 반영돼요 | · Restart the game to see the changes |
| `common.characterTreeImported` | `src/companion/common.tsx:132` | 캐릭터 트리를 불러왔어요. | Character passive tree imported. |
| `common.characterTreeCleared` | `src/companion/common.tsx:133` | 비교 트리를 초기화했어요. 이후 로그부터 반영해요. | Comparison tree reset. Future log changes will still be tracked. |
| `common.openXml` | `src/companion/common.tsx:146` | .xml 열기 | Open .xml |
| `common.oddsSource` | `src/shared/format.ts:108` | poe2db.tw 커뮤니티 가중치(Krakenbul 추정, CC BY-NC-SA 3.0) | poe2db.tw community weights (Krakenbul estimates, CC BY-NC-SA 3.0) |
| `acts.act` | `src/shared/format.ts:47` | `{act}막` | `Act {act}` |
| `acts.interlude` | `src/shared/format.ts:47` | `막간 {interlude}` | `Interlude {interlude}` |
| `acts.endgame` | `src/shared/format.ts:46` | 엔드게임 | Endgame |
| `time.pinned` | `src/shared/format.ts:12` | 고정 | Pinned |
| `time.pinnedSeconds` | `src/shared/format.ts:13` | `고정 · {seconds}초` / `{seconds}초` | `Pinned · {seconds}s` / `{seconds}s` |
| `time.am` / `time.pm` | `src/shared/format.ts:273` | 오전 / 오후 | AM / PM |
| `affix.openSlotsUnknown` | `src/shared/format.ts:78` | 빈 옵션 자리: 확인 불가 (Ctrl+Alt+C로 다시 복사해 보세요.) | Open affix slots: Unknown (try copying again with Ctrl+Alt+C). |
| `affix.openSlotsSimple` | `src/shared/format.ts:80` | `접두 {prefix}자리 · 접미 {suffix}자리 남음` | `{prefix} Prefix · {suffix} Suffix open` |
| `affix.sideFull` / `sideOpen` | `src/shared/format.ts:82` | 가득 참 / `{free}자리 남음` | Full / `{free} open` |
| `affix.tierValue` | `src/shared/format.ts:192` | `{tier} / 최고 {best}` | `{tier} / Best {best}` |
| `affix.rank` | `src/shared/format.ts:198` | `{rank}순위` | `#{rank}` |
| `affix.unknownMod` | `src/shared/format.ts:211` | `확인되지 않은 옵션: {text}` | `Unrecognized mod: {text}` |
| `affix.rollPct` | `src/shared/format.ts:216` | `옵션 수치가 범위 안에서 {rollPct}% 위치예요. (100%가 최고)` | `Mod rolls are at {pct}% of their range. (100% is max)` |
| `verdict.orb.loseGoodChance` | `src/shared/format.ts:154` | `좋은 옵션이 제거될 확률 {pct}%` | `{pct}% chance to remove a wanted mod` |
| `verdict.orb.wantedChance` | `src/shared/format.ts:156` | `원하는 옵션이 붙을 확률 {pct}% (추정)` | `{pct}% chance to hit a wanted mod (est.)` |
| `verdict.orb.highTierChance` | `src/shared/format.ts:158` | `{highTier}으로 붙을 확률 {pct}% (추정)` | `{pct}% chance for {highTier} (est.)` |
| `verdict.orb.oddsUnavailable` | `src/shared/format.ts:160` | 남은 자리를 확인할 수 없어 확률을 계산하지 못했어요. | Could not calculate odds because open affix slots are unknown. |
| `verdict.orb.noUsefulOrb` | `src/shared/format.ts:179` | 쓸 만한 오브가 없어요. | No useful orb to apply. |
| `verdict.orb.recommended` | `src/shared/format.ts:176` | `추천 오브: {orb} — {reason}` | `Recommended Orb: {orb} — {reason}` |

### 2.2 Build Guide Tab (`BuildTab.tsx`, `PassiveStatus.tsx`, `GemSyncStatus.tsx`)

| Key | File | Korean Original | English Translation |
|---|---|---|---|
| `build.selectHeading` | `BuildTab.tsx:284` | 빌드 고르기 | Select Build |
| `build.emptyTitle` | `BuildTab.tsx:32` | 아직 빌드가 없어요 | No builds yet |
| `build.emptyBody` | `BuildTab.tsx:34` | Claude나 Codex에게 `%USERPROFILE%\POE2Coach` 폴더에서 빌드를 조사해 달라고 해 보세요. 만든 파일이 여기에 바로 나타나요. | Ask Claude or Codex to research a build in the `%USERPROFILE%\POE2Coach` folder. Created build files will appear here automatically. |
| `build.badgeErrors` | `BuildTab.tsx:46` | `오류 {n}개` | `{n} error` / `{n} errors` |
| `build.badgeWarnings` | `BuildTab.tsx:46` | `경고 {n}개` | `{n} warning` / `{n} warnings` |
| `build.badgeOk` | `BuildTab.tsx:46` | 문제 없음 | No issues |
| `build.fileFallback` | `BuildTab.tsx:20` | 파일 | File |
| `build.candidates` | `BuildTab.tsx:21` | `(후보: {list})` | `(Candidates: {list})` |
| `build.errorsTitle` | `BuildTab.tsx:286` | 오류를 해결해야 가이드를 사용할 수 있어요 | Fix these errors before using this guide |
| `build.warningsTitle` | `BuildTab.tsx:287` | 참고할 점 | Notes & Warnings |
| `build.kicker` | `BuildTab.tsx:295` | `목표 빌드 · 조사: {researcher} · 기준 패치 {patch}` | `Target Build · Researched by: {researcher} · Patch {patch}` |
| `build.openSolvedExile` | `BuildTab.tsx:308` | Solved Exile에서 열기 | Open in Solved Exile |
| `build.openSolvedExileTitle` | `BuildTab.tsx:305` | 빌드 코드를 복사하고 Solved Exile을 열어요 | Copy build code and open Solved Exile |
| `build.noPobCodeTitle` | `BuildTab.tsx:305` | 이 빌드에는 PoB 코드가 없어요 | This build does not include a PoB code |
| `build.solvedExileOpened` | `BuildTab.tsx:271` | 빌드 코드를 복사하고 Solved Exile을 열었어요. Import → Paste code or link에 붙여 넣어 주세요. | Build code copied and Solved Exile opened. Paste it under Import → Paste code or link. |
| `build.sendToGame` | `BuildTab.tsx:311` | 게임에 가이드 보내기 | Export Guide to Game |
| `build.stagesAriaLabel` | `BuildTab.tsx:320` | 레벨 구간 | Level Stages |
| `build.stageButton` | `BuildTab.tsx:323` | `레벨 {start}~{end} · {title}` | `Lv. {start}–{end} · {title}` |
| `build.stageCurrent` | `BuildTab.tsx:324` | 현재 단계 | Current Stage |
| `build.stageProgressTargets` | `format.ts:41` | `목표 {done}/{total}` | `Targets {done}/{total}` |
| `build.stageProgressWithPath` | `format.ts:42` | `목표 {done}/{total} · 경로 {taken}/{pathTotal}` | `Targets {done}/{total} · Path {taken}/{pathTotal}` |
| `build.gems.heading` | `BuildTab.tsx:334` | 젬 세공 계획 | Gem Plan |
| `build.gems.col*` | `BuildTab.tsx:67-70` | 레벨 / 스킬 젬 / 보조 젬 / 상태 | Level / Skill Gem / Support Gems / Status |
| `build.gems.supportCheckboxAria` | `BuildTab.tsx:87` | `{skill} 보조 {support}` | `{skill} support {support}` |
| `build.gems.status.*` | `format.ts:24` | 완료 / 다음 / 예정 | Done / Next / Upcoming |
| `build.slots.heading` | `BuildTab.tsx:339` | 장비 기준 | Gear Criteria |
| `build.slots.avoid` | `BuildTab.tsx:119` | `피할 것: {list}` | `Avoid: {list}` |
| `build.keyItems.heading` | `BuildTab.tsx:144` | 핵심 아이템 | Key Items |
| `build.keyItems.summary` | `BuildTab.tsx:146` | `핵심 아이템 {total}개 중 {found}개 발견 · 빌드 파일에 적힌 아이템이에요. 주우면 게임 화면에 {strong}으로 바로 알려 드려요.` | `Found {found} of {total} key items · Listed in the build file. When you evaluate one in-game, the overlay highlights it as {strong}.` |
| `build.keyItems.col*` | `BuildTab.tsx:152-157` | 부위 / 아이템 / 종류 / 언제부터 / 이유 / 상태 | Slot / Item / Type / From / Why / Status |
| `build.keyItems.kindUnique` / `kindBase` | `BuildTab.tsx:168` | 고유 / 베이스 | Unique / Base |
| `build.keyItems.minItemLevel` | `BuildTab.tsx:169` | `아이템 레벨 {level} 이상` | `iLv. {level}+` |
| `build.keyItems.fromStart` | `BuildTab.tsx:171` | 처음부터 | From start |
| `build.keyItems.stageFallback` | `BuildTab.tsx:171` | `{stage}단계` | `Stage {stage}` |
| `build.keyItems.statusFound` / `statusPending` | `BuildTab.tsx:173` | `✓ 발견 · {time}` / `● 아직` | `✓ Found · {time}` / `● Not yet` |
| `build.targets.heading` | `BuildTab.tsx:344` | 목표 노드 | Target Passive Nodes |
| `build.targets.hint` | `BuildTab.tsx:347` | 찍은 노드는 표시해 두거나 위에 빌드 코드를 붙여 넣으면 레벨업 카드가 다음 목표로 넘어가요. | Check off allocated nodes or paste your build code above so level-up cards advance to the next target. |
| `build.targets.inTreeBadge` | `BuildTab.tsx:199` | 내 트리 | In My Tree |
| `build.tips.heading` | `BuildTab.tsx:353` | 팁 | Tips |
| `build.characterPaste.heading` | `BuildTab.tsx:216` | 내 캐릭터 비교하기 | Compare My Character |
| `build.characterPaste.description` | `BuildTab.tsx:219` | PoB나 Solved Exile에서 내 캐릭터의 빌드 코드를 복사해 붙여 넣거나 내보낸 `.xml` 파일을 열면 찍은 노드를 목표와 비교해요. 코드는 내 PC에서만 처리되며 AI로 전송하지 않아요. | Paste your character's PoB or Solved Exile build code, or open an exported `.xml` file, to compare allocated passives against the build plan. Codes are processed locally and never sent to AI. |
| `build.characterPaste.treeSummary` | `BuildTab.tsx:224` | `내 트리 · 확인된 노드 {n}개` | `My Tree · {n} recognized nodes` |
| `build.characterPaste.unknownNodes` | `BuildTab.tsx:225` | `현재 게임 데이터에 없는 노드 {n}개는 뺐어요` | `Excluded {n} nodes missing from current game data` |
| `build.characterPaste.offPlanNodes` | `BuildTab.tsx:226` | `계획 밖 노드 {n}개` | `{n} off-plan nodes` |
| `build.characterPaste.resetTree` | `BuildTab.tsx:228` | 비교 트리 초기화 | Reset Comparison Tree |
| `build.characterPaste.inputAriaLabel` | `BuildTab.tsx:237` | 내 캐릭터 빌드 코드나 XML | Character build code or XML |
| `build.characterPaste.inputPlaceholder` | `BuildTab.tsx:238` | 빌드 코드나 XML 붙여넣기 | Paste build code or XML |
| `build.characterPaste.compareButton` | `BuildTab.tsx:244` | 비교하기 | Compare |
| `passiveStatus.warning` / `watching` / `waiting` | `PassiveStatus.tsx:9` | 패시브 동기화 확인 필요 / 패시브 로그 연동 중 / 패시브 로그 대기 중 | Passive Sync Needs Attention / Passive Log Syncing / Waiting for Passive Log |
| `passiveStatus.pobLevel` / `pobTree` | `PassiveStatus.tsx:10` | `PoB Lv.{level}` / `PoB 트리` | `PoB Lv.{level}` / `PoB Tree` |
| `passiveStatus.logCount` / `latest` | `PassiveStatus.tsx:11-12` | `로그 반영 {n}개` / `최근 {latest}` | `{n} log updates` / `Latest: {latest}` |
| `passiveStatus.waitingHint` | `PassiveStatus.tsx:16` | 게임 로그에서 캐릭터의 레벨업을 확인한 뒤 새로 찍은 노드를 반영해요. | Newly allocated nodes will be synced after a level-up is detected in the game log. |
| `passiveStatus.partialHint` | `PassiveStatus.tsx:18` | 로그로 확인한 변경만 표시해요. 전체 트리를 맞추려면 최신 PoB 코드를 가져오세요. | Showing log-detected changes only. Import your latest PoB code to sync your full tree. |
| `gemSyncStatus.synced` / `idle` | `GemSyncStatus.tsx:27` | `장착 젬 반영 · 스킬 {skills}개 · 보조 연결 {links}개` / `장착 젬 동기화` | `Equipped Gems Synced · {skills} skills · {links} support links` / `Equipped Gem Sync` |
| `gemSyncStatus.buildTabHint` | `GemSyncStatus.tsx:30` | 내 캐릭터 PoB 코드를 복사해 젬만 갱신할 수 있어요. 체크를 풀면 다음 동기화까지 다시 안내해요. | Copy your character's PoB code to update gems only. Unchecking a gem re-enables reminders until the next sync. |
| `gemSyncStatus.gearTabHint` | `GemSyncStatus.tsx:31` | 내 장비를 동기화하면 캐릭터 코드나 연결한 XML의 장착 젬도 함께 반영해요. | Syncing My Gear also updates equipped gems from your character code or watched XML. |
| `gemSyncStatus.syncButton` / `checking` | `GemSyncStatus.tsx:34` | 젬만 동기화 / 확인 중… | Sync Gems Only / Checking… |

### 2.3 Passive Roadmap (`RoadmapTab.tsx`, `roadmap/shared.tsx`, `TreeView.tsx`, `TreeCanvas.tsx`, `Achievements.tsx`, `GemsView.tsx`, `Pipeline.tsx`, `tree.ts`)

| Key | File | Korean Original | English Translation |
|---|---|---|---|
| `roadmap.title` | `RoadmapTab.tsx:81` | 패시브 로드맵 | Passive Roadmap |
| `roadmap.views.*` | `RoadmapTab.tsx:18-21` | 트리 / 도전과제 / 스킬 젬 / 진행 순서 | Tree / Milestones / Skill Gems / Workflow |
| `roadmap.noBuildTitle` / `noBuildBody` / `goToBuilds` | `RoadmapTab.tsx:60-63` | 빌드를 먼저 골라 주세요 / 패시브 로드맵은 고른 빌드의 목표 노드와 젬 계획으로 만들어요. / 빌드 가이드로 가기 | Select a build first / The Passive Roadmap is built from your selected build's target passives and gem plan. / Go to Build Guide |
| `roadmap.drawingTree` | `RoadmapTab.tsx:69` | 패시브 트리를 그리는 중… | Rendering passive tree… |
| `roadmap.allocatedPoints` / `confirmedPoints` | `RoadmapTab.tsx:86` | 찍은 포인트 / 확인된 포인트 | Allocated Points / Confirmed Points |
| `roadmap.recommendedPoints` / `estimatedSuffix` | `RoadmapTab.tsx:89-90` | `/ 추천 {n}` / ` (추정)` | `/ {n} planned` / ` (est.)` |
| `roadmap.offPlanCount` | `RoadmapTab.tsx:92` | `계획 밖 {n}` | `Off-plan {n}` |
| `roadmap.pointsNote` | `roadmap/shared.tsx:11` | 시작 노드와 전직 노드는 포인트에 포함되지 않아요 | Class start and Ascendancy nodes do not count toward passive points |
| `roadmap.offUncounted` | `roadmap/shared.tsx:14` | 이 빌드는 단계별 PoB 경로가 없어서 계획 밖 노드를 집계하지 않아요 | This build has no per-stage PoB paths, so off-plan nodes are not counted |
| `roadmap.noNext.allDone` | `roadmap/shared.tsx:28` | 모든 목표 노드를 찍었어요 | All target nodes allocated |
| `roadmap.noNext.levelUnknown` | `roadmap/shared.tsx:29` | 현재 레벨이 아직 확인되지 않았어요 · 게임에서 레벨이 오르면 다음 목표를 골라요 | Character level unknown · Level up in-game to pick the next target |
| `roadmap.noNext.noStage` | `roadmap/shared.tsx:31` | `레벨 {level}에 맞는 단계가 빌드에 없어요` | `No build stage covers level {level}` |
| `roadmap.noNext.stageDone` / `stageDoneNext` | `roadmap/shared.tsx:33` | `{stage}단계에서 남은 목표가 없어요` (`· 다음 목표는 레벨 {lv}부터`) | `No remaining targets in Stage {stage}` (`· Next targets start at Lv. {lv}`) |
| `roadmap.cost.ascendancy` | `roadmap/shared.tsx:60` | 전직 노드예요 · 전직 시련에서 받은 포인트로 찍어요 | Ascendancy node · Allocated using Ascendancy Trial points |
| `roadmap.cost.locked` / `lockedWithCost` | `roadmap/shared.tsx:62` | `레벨 {lv}부터 · {cost}포인트 필요 — {stage}단계 목표예요` | `From Lv. {lv} · {cost} points needed — Stage {stage} target` |
| `roadmap.cost.unreachable` / `needPob` | `roadmap/shared.tsx:63` | 찍은 트리에서 이어지는 길을 찾지 못했어요 / PoB 코드를 붙여 넣으면 남은 포인트를 알려 줘요 | No path found from your current tree / Paste a PoB code to see points remaining |
| `roadmap.cost.onePoint` / `morePoints` | `roadmap/shared.tsx:64-65` | 1포인트로 바로 찍을 수 있어요 / `{cost}포인트 더 투자하면 도달해요` | 1 point away — ready to allocate / `{cost} more points to reach` |
| `roadmap.stageState.*` | `roadmap/shared.tsx:79-85` | `✓ 완료` / `잠김 · 레벨 {lv}부터` / `진행 중` / `지난 단계` / `예정` | `✓ Complete` / `Locked · Lv. {lv}+` / `In Progress` / `Past Stage` / `Upcoming` |
| `roadmap.tree.modes.*` | `TreeView.tsx:11-14` | 비교 / 겹쳐 보기 / 내 트리 / 추천 트리 | Compare / Overlay / My Tree / Build Tree |
| `roadmap.tree.nodeState.*` | `TreeView.tsx:27-35` | 찍음 / 다음 목표 / 빌드 추천 · 아직 안 찍음 / 빌드 추천 · 레벨 달성 후 / 계획 밖 · 내가 찍음 / 추천 경로 · 아직 안 찍음 / 추천 경로 · 찍음 / 내가 찍음 · 추천 경로 밖 / 추천 트리 밖 | Allocated / Next Target / Planned · Not Allocated / Planned · Unlocks Later / Off-Plan · Allocated / Planned Path · Not Allocated / Planned Path · Allocated / Allocated · Outside Path / Outside Build Tree |
| `roadmap.tree.noteBuild` / `noteCoach` | `TreeView.tsx:234-238` | 빌드 메모 / 코치 메모 | Build Note / Coach Note |
| `roadmap.tree.noteOffPlan` / `noteRoute` | `TreeView.tsx:236-238` | 빌드 계획에 없는 노드예요. 다음 리스펙 때 되돌릴 후보예요. / 목표 노드로 가는 길에 있는 노드예요. | This node is not in the build plan. Consider refunding it on your next respec. / Travel node along the path to a target passive. |
| `roadmap.tree.searchPlaceholder` / `searchNoHit` | `TreeView.tsx:263,273` | 목표 이름이나 영어로 검색 / 찾는 노드가 없어요 · 목표가 아닌 노드는 영어 이름으로 찾아요 | Search by target or English node name / No matching nodes · Search non-target nodes by English name |
| `roadmap.tree.zoomOut` / `zoomIn` / `fitAll` / `goToNext` | `TreeView.tsx:290-301` | 축소 / 확대 / 전체 / 다음 목표로 | Zoom out / Zoom in / Fit All / Next Target |
| `roadmap.tree.splitMine` / `splitPlan` | `TreeView.tsx:359-362` | `← 내 트리 · 찍은 {n}` / `추천 트리 · {n} →` | `← My Tree · {n} pts` / `Build Tree · {n} pts →` |
| `roadmap.tree.legend.hintCompare` | `TreeView.tsx:397` | 가운데 슬라이더를 드래그해 비교 · 빈 화면을 드래그해 이동 · 휠로 확대/축소 | Drag center slider to compare · Drag canvas to pan · Scroll to zoom |
| `roadmap.tree.legend.hintDefault` | `TreeView.tsx:397` | 숫자는 찍는 순서 · 겹치는 숫자는 확대하면 보여요 · 드래그해 이동 · 휠로 확대/축소 | Numbers show allocation order · Zoom in to reveal overlapping badges · Drag to pan · Scroll to zoom |
| `roadmap.tree.footer` / `footerEstimated` | `TreeView.tsx:401-402` | `트리 이미지와 노드 아이콘, 효과 설명은 GGG 공식 패시브 트리 데이터(커밋 {c})를 바탕으로 표시해요` (`· PoB 경로가 없는 단계는 가장 짧은 길로 계산한 추정 경로예요`) | `Tree layout, node icons, and stat descriptions from GGG official passive tree data (commit {c})` (`· Stages without a PoB path use shortest-path estimates`) |
| `roadmap.tree.fact*` | `TreeView.tsx:439-447` | 순서 / 단계 / 더 필요한 포인트 | Order / Stage / Points Needed |
| `roadmap.tree.noTreeTitle` / `noTreeBody` | `TreeView.tsx:476-477` | 등록된 내 트리가 없어요 / PoB 코드를 붙여 넣으면 찍은 노드가 금색으로 보여요. 빌드에 단계별 PoB 경로가 있으면 계획 밖 노드는 빨간색이에요. | No character tree imported / Paste a PoB code to highlight your allocated nodes in gold. If the build has per-stage PoB paths, off-plan nodes appear in red. |
| `roadmap.tree.imageLoadError` | `TreeCanvas.tsx:41` | `트리 이미지({name})를 불러오지 못했어요.` | `Failed to load passive tree image ({name}).` |
| `roadmap.tree.treeLoadError` | `src/shared/tree.ts:148` | `패시브 트리 데이터를 읽지 못했어요 ({status}).` | `Failed to load passive tree data ({status}).` |
| `roadmap.tree.nodeKinds.*` | `src/shared/tree.ts:412-420` | 일반 패시브 / 주요 패시브 / 핵심 패시브 / 주얼 소켓 / 시작 지점 / 특화 / 전직 패시브 / 전직 주요 패시브 / 전직 시작 | Small Passive / Notable Passive / Keystone Passive / Jewel Socket / Class Start / Mastery / Ascendancy Passive / Ascendancy Notable / Ascendancy Start |
| `roadmap.achievements.cheerTitle` | `Achievements.tsx:70` | `{stage}단계 ‘{title}’ 완료!` | `Stage {stage} “{title}” Complete!` |
| `roadmap.achievements.cheerSummary` / `cheerNext` / `cheerAllDone` | `Achievements.tsx:73-76` | `목표 노드 {n}개를 모두 찍었어요.` (`다음은 {stage}단계 ‘{title}’(레벨 {s}~{e})이며, 목표 노드는 {n}개예요.` / `빌드의 모든 단계를 마쳤어요.`) | `All {n} target nodes allocated.` (`Up next: Stage {stage} “{title}” (Lv. {s}–{e}) with {n} target nodes.` / `You have completed every stage of the build.`) |
| `roadmap.achievements.markDoneManual` / `undoLastManual` | `Achievements.tsx:107,228` | 직접 완료 표시 / 마지막 체크 취소 | Mark Complete / Undo Last Check |
| `roadmap.achievements.badge*` | `Achievements.tsx:9,194,213` | `✓ 달성` / `● 다음 목표` / `예정` / `레벨 {lv}부터` / `직접 체크` | `✓ Done` / `● Next Target` / `Upcoming` / `From Lv. {lv}` / `Manual Check` |
| `roadmap.achievements.footer` | `Achievements.tsx:251` | 노드 아이콘과 효과 문구: GGG 공식 패시브 트리 데이터 · 한국어 이름과 메모: 빌드 계획 파일 | Node icons & stat text: GGG official passive tree data · Custom names & notes: Build plan file |
| `roadmap.gems.*` | `GemsView.tsx:25-163` | 이 빌드에는 젬 계획이 없어요. / 레벨별 해금 젬 / `✓ 장착 완료` / `● 지금 장착할 차례` / `지금 사용 가능` / `다음 해금 예정` / 젬 그림은 GGG 이미지 서버에서 불러와요… | This build does not have a gem plan. / Gem Unlocks by Level / `✓ Equipped` / `● Ready to Equip` / `Available Now` / `Unlocks Next` / Gem artwork is loaded from GGG's CDN… |
| `roadmap.pipeline.step1..5` | `Pipeline.tsx:62-297` | 1. 빌드 가져오기 / 2. 추적할 노드 선정 / 3. 내 캐릭터 비교하기 / 4. 레벨업 시 다음 목표 안내 / 5. 게임 내 가이드 (.build) (+ 모든 본문·상태·미리보기) | 1. Import Build / 2. Select Target Nodes / 3. Compare My Character / 4. Level-Up Guidance / 5. In-Game Guide (.build) (full text in `frontend.en.json`) |

### 2.4 My Gear & Gear Sync Settings (`GearTab.tsx`, `gear/*.tsx`, `shared/gear.ts`)

| Key | File | Korean Original | English Translation |
|---|---|---|---|
| `gear.title` | `GearTab.tsx:93` | 내 장비 | My Gear |
| `gear.kickerWithPlan` / `kickerNoPlan` | `GearTab.tsx:90` | `목표 빌드 · {name} · 기준 패치 {patch}` / 목표 빌드를 고르면 장비마다 판단해요 | `Target Build · {name} · Patch {patch}` / Select a target build to evaluate each equipped slot |
| `gear.emptyTitle` | `GearTab.tsx:134` | 장비를 아직 가져오지 않았어요 | No gear synced yet |
| `gear.emptyLineCode` | `GearTab.tsx:136` | pob.co.kr(확장 설치 후 카카오 로그인)에서 내 캐릭터를 불러와 '코드 복사'를 누른 뒤 위의 '지금 동기화'를 눌러요. 앱은 그때 클립보드를 한 번만 읽어요. | Export your character build code from Path of Building 2 or Solved Exile, copy it, and click "Sync Now" above. The app reads the clipboard once when you click. |
| `gear.emptyLineFile` | `GearTab.tsx:139` | Path of Building의 .xml 파일을 지켜보게 하려면 설정 › 장비 동기화에서 파일을 골라요. | To watch a Path of Building .xml file automatically, select it under Settings › Gear Sync. |
| `gear.syncBar.*` | `shared/gear.ts:253-355` | 지금 동기화 / 동기화하는 중이에요… / 아직 동기화하지 않았어요 / 바뀐 것 보기 / `레벨이 {n} 올랐어요` / 다시 동기화할 때예요 / 바뀐 장비 없음 / AI를 부르지 않았어요 / 자동 동기화: … / 플라스크·부적은 목록에만 있고 판단하지 않아요 | Sync Now / Syncing gear… / Not synced yet / View Changes / `Gained {n} levels` / Time to sync again / No gear changes / No AI call was made / Auto-sync: … / Flasks & charms are listed for reference only and not evaluated |
| `gear.resistTable.*` | `ResistTable.tsx:7-31` | 저항 / 원소 / 지금 값 / 최대 75%까지 / 판단 / 빌드 코드에 PoB가 계산한 값이 있으면 그 값을 써요… | Resistances / Element / Current / To 75% Cap / Status / Uses PoB's calculated values when present… |
| `gear.priorities.*` | `ResistTable.tsx:41-43` | 먼저 바꿀 곳 / 지금 단계에서 급하게 바꿀 장비가 없어요. | Upgrade First / No urgent gear upgrades needed for this stage. |
| `gear.sidePanel.*` | `SidePanel.tsx:36-145`, `gear.ts:428-453` | AI 개별 리뷰 / AI가 이 장비를 보는 중이에요… / 이 장비 AI 리뷰 받기 / 다시 묻기 / 예전 기준 / 바꿀 때 찾을 옵션 / 빌드가 바뀌었으면 다시 묻기 / 동기화 전에 끼던 것 — … / 없음 — 이 장비를 유지하세요 | AI Slot Review / AI is reviewing this item… / Get AI Review for This Slot / Ask Again / Outdated Criteria / Look for on upgrade: / Re-evaluate with current build / Equipped before sync — … / None — keep this item |
| `gear.saveToGear.*` | `SaveToGear.tsx:13-20` | 내 장비로 저장 / 저장하는 중… / `내 장비 › {part}(으)로 저장했어요.` | Save to My Gear / Saving… / `Saved to My Gear › {part}.` |
| `gear.settings.*` | `GearSyncSettings.tsx:40-129`, `gear.ts:370-421` | 장비 동기화 / 동기화 방법 (①~④) / 지켜볼 파일 / 언제 다시 동기화할지 / 동기화한 뒤 리뷰 / 지금 설정으로는 / 밖으로 나가는 것 | Gear Sync / Sync Method (①–④) / Watched File / When to Remind / Re-sync / After Syncing / With Current Settings / What Leaves Your PC |

### 2.5 Progress, Item Evaluation, Ask Coach, Settings & Accounts (`ProgressTab.tsx`, `ItemsTab.tsx`, `ChatTab.tsx`, `ChatSessions.tsx`, `SettingsTab.tsx`, `AccountsPanel.tsx`, `HotkeyPanel.tsx`)

| Key | File | Korean Original | English Translation |
|---|---|---|---|
| `progress.heading` / `empty` | `ProgressTab.tsx:17-18` | 오늘 있었던 일 / 아직 기록이 없어요. 게임을 하면 레벨업, 새 막, 반복 사망 기록이 여기에 표시돼요. | Today's Activity / No activity yet today. Level-ups, new acts, and repeated deaths will appear here as you play. |
| `items.heading` / `instructions` | `ItemsTab.tsx:232-236` | 아이템 평가 / 게임에서 아이템에 마우스를 올리고 Ctrl+Alt+C를 누른 뒤 평가 키(기본 F2)를 누르면… | Item Evaluation / Hover over an item in-game, press Ctrl+Alt+C, then press the Evaluate key (default F2)… |
| `items.quickEvalButton` / `quickEvalBusy` / `quickEvalHint` | `ItemsTab.tsx:246-248` | 클립보드 빠른 평가 / 평가 중… / 버튼을 누르면 복사한 아이템을 한 번 읽고 AI 없이 내역에 저장해요. | Quick Eval from Clipboard / Evaluating… / Reads the copied item once and saves a local evaluation without using AI. |
| `items.section*` / `col*` | `ItemsTab.tsx:52-186` | 옵션 / 자리 / 등급 / 빌드 순위 / 오브 / 원하는 옵션 / 판단 / 좋은 옵션 / 아쉬운 옵션 / 아이템 / 앱 계산 | Modifiers / Affix / Tier / Build Rank / Orb / Wanted Mod / Verdict / Good Mods / Weak / Missing Mods / Item Details / App Local |
| `chat.heading` / `examples` | `ChatTab.tsx:18,173` | 코치에게 묻기 / `["2막 보스 패턴 알려 주세요", "카오스 오브 써도 될까요?", "현재 레벨에서 뭘 준비해야 할까요?"]` | Ask Coach / `["What are the Act 2 boss mechanics?", "Should I use a Chaos Orb on this?", "What should I prepare at my current level?"]` |
| `chat.auto*` / `switched*` | `ChatTab.tsx:47,122,176,180` | 자동 / 자동: 쓸 수 있는 AI에게 Claude → Codex → agy 순서로 물어요. / 이제부터 자동으로 골라요 / `이제부터 {p}가 답해요` | Auto / Auto: Queries available AIs in order: Claude → Codex → agy. / Switched to Auto AI selection. / `Now answering with {p}.` |
| `chat.inputPlaceholder` / `send` / `thinking` | `ChatTab.tsx:269-280` | 무엇이든 물어보세요. Enter로 보내고 Shift+Enter로 줄을 바꿔요. / 보내기 / 답변을 작성하는 중… | Ask anything. Press Enter to send, Shift+Enter for a new line. / Send / Writing answer… |
| `chat.sessions.*` | `ChatSessions.tsx:22-39` | `대화 기록 {n}` / 새 대화 / `{title} · 질문 {n}개 · {date} · #{id}` / 삭제 / 이 대화를 삭제할까요? 삭제한 기록은 복구할 수 없어요. / 취소 / 대화 삭제 | `Chats ({n})` / New Chat / `{title} · {n} questions · {date} · #{id}` / Delete / Delete this chat? Deleted history cannot be recovered. / Cancel / Delete Chat |
| `accounts.*` | `AccountsPanel.tsx:11-87`, `format.ts:279-349` | 새로고침 / 확인 중… / 로그인 / 한도 소진 / 로그인됨 / 로그인 필요 / 확인 못 함 / 설치 안 됨 / 로그인 창에서 진행해 주세요… / 묻는 순서… / 앱은 API 키나 로그인 정보를 저장하지 않아요. | Refresh / Checking… / Sign In / Limit Reached / Signed in / Sign-in required / Could not check / Not installed / Complete sign-in in the opened window… / Fallback order… / This app never stores API keys or login credentials. |
| `hotkeys.*` | `HotkeyPanel.tsx:40-64` | 게임 창 활성 / 단축키 대기 중 / 오버레이 숨김·켜짐 / 최근 게임 창에서 등록한 키 / 게임은 관리자 권한, 코치는 일반 권한… / 최근 단축키 입력 / 단축키 평가 | Game Window Active / Hotkeys on Standby / Overlay Hidden·On / Last registered in-game keys / The game is running as Administrator while Coach is not… / Last hotkey pressed / Last hotkey eval |
| `settings.*` | `SettingsTab.tsx:11-224` | 게임 로그 파일 / 단축키 (F2·F3·F4 계열) / 젬 알림 / 평가 방식 (자동·레벨·빠른·상세) / 카드 위치 (오른쪽 위·오른쪽 가운데·왼쪽 위) / 카드 방식 (게임 화면 오버레이·Windows 알림) / 추적할 캐릭터 / AI 계정 / 레벨 직접 바꾸기 | Game Log File / Hotkeys (F2·F3·F4 groups) / Gem Alerts / Evaluation Mode (Auto·Level·Quick·Detailed) / Card Position (Top Right·Middle Right·Top Left) / Card Display (In-Game Overlay·Windows Notifications) / Tracked Character / AI Accounts / Set Level Manually |

### 2.6 In-Game Overlay (`overlay/App.tsx`, `Alert.tsx`, `Card.tsx`, `GearComparison.tsx`, `GearToast.tsx`, `GuideCard.tsx`, `GemGuide.tsx`)

| Key | File | Korean Original | English Translation |
|---|---|---|---|
| `overlay.hiddenChip` / `missedAlerts` / `shownChip` | `overlay/App.tsx:179-184` | `오버레이 숨김 · {key} 다시 표시` / `놓친 알림 {n}` / 오버레이 켜짐 | `Overlay Hidden · {key} to Show` / `{n} missed` / Overlay Shown |
| `overlay.alert.*` | `overlay/Alert.tsx:31-61` | `패시브 +1` / `새 젬 {name} 외 {n}` / `다음 목표 {name}` / 저항과 생명력 점검 / 반복 사망 / `같은 지역 {n}번째 · 저항과 생명력 점검` | `Passive +1` / `New Gem {name} +{n}` / `Next {name}` / Check resists & life / Repeated Death / `Death #{n} here · Check resists & life` |
| `overlay.card.*` | `overlay/Card.tsx:12-250` | AI 코치 / 방금 / AI 분석 중 / `{s}초` / AI 재시도 / AI 교체 비교 / AI 상세 평가 / AI 답변 대기 중 / AI 평가 완료 / 닫기 / 같은 아이템의 이전 평가 결과예요… / 아이템에 마우스를 올리고 Ctrl+Alt+C를 누른 뒤 평가 키를 눌러 주세요. | AI Coach / Just now / AI Analyzing / `{s}s` / Retry AI / AI Swap Compare / AI Detailed Eval / Waiting for AI… / AI Evaluated / Close / Cached result for this item… / Hover over an item, press Ctrl+Alt+C, then press the Evaluate key. |
| `overlay.comparison.*` | `overlay/GearComparison.tsx:5-103` | 얻음·잃음·변화 / 복사 장비·내 장비 / 이 카드만 적용 · `{key}` 내 장비로 복귀 / 다른 장비 복사 후 `{key}` 이 카드와 비교 / 비교 보류 / 비교한 옵션 차이 없음 / 교체 의견 없음 / 복사한 기준·동기화 기준·교체 후보 / `이 외 옵션 변화 {n}개` / 후보 평가 / 같은 장비 조합의 이전 AI 답변이에요. | Gain·Loss·Diff / Copied Gear·My Gear / This card only · `{key}` Return to My Gear / Copy other gear, then `{key}` Compare here / Comparison Skipped / No difference in compared modifiers / No Swap Opinion / Copied Reference·Synced Reference·Candidate / `{n} more mod changes` / Candidate Eval / Cached AI answer for this exact item pair. |
| `overlay.gearToast.*` | `overlay/GearToast.tsx:17-29` | 장비 동기화 / 동기화 / `외 {n}` | Gear Sync / Synced / `+{n} more` |
| `overlay.guide.*` | `overlay/GuideCard.tsx:10-22` | 육성 가이드 / 레벨업 · 지금 할 일 / 지금 할 일 / 지금 확인 / 다음 젬 / 패시브 목표 / 닫기 | Leveling Guide / Level Up · Do Now / Do Now / Check Now / Next Gem / Passive Target / Close |
| `overlay.gemGuide.*` | `overlay/GemGuide.tsx:34-140` | 젬 육성 가이드 / 레벨업 · 젬 가이드 / 젬 가이드 / `젬 Lv.{n}+` / 보조·스킬·정신력 / `{name}에 연결` / 캐릭터 / `+{n}레벨` / 지금 / 지금 찍을 젬 / 곧 찍을 젬 / `{n}묶음` / 지금 필요한 젬을 모두 확인했어요. / 3레벨 안에 없음 · 다음 예정 Lv.{n} / 3레벨 안에 예정된 젬이 없어요. / 장착 확인·이전 장착 기록 / `✓ {name} 묶음 완료` / 계속·다음 / 완료 취소·묶음 완료 / 예정 · 미리 보기 | Gem Leveling Guide / Level Up · Gem Guide / Gem Guide / `Gem Lv.{n}+` / Support·Skill·Spirit / `Link to {name}` / Char / `+{n} Lv.` / Now / Ready Now / Coming Soon / `{n} sets` / All gems needed right now are checked off. / None within 3 levels · Next at Lv. {n} / No gems scheduled within the next 3 levels. / Equipped·Previous Equipped / `✓ {name} set marked done` / Continue·Next / Undo·Mark Set Done / Upcoming · Preview |

---

## 3. Rust Backend, Core Library & CLI Translation Table

### 3.1 Tauri Config, App Entry & Tray (`tauri.conf.json`, `src-tauri/src/main.rs`)

| Key | File | Korean Original | English Translation |
|---|---|---|---|
| `app.productName` | `tauri.conf.json:3` | POE2 AI 코치 | POE2 AI Coach |
| `app.companionWindowTitle` | `tauri.conf.json:18` | POE2 AI 코치 | POE2 AI Coach |
| `app.overlayWindowTitle` | `tauri.conf.json:25` | POE2 AI 코치 알림 | POE2 AI Coach Alerts |
| `app.tray.tooltip` | `main.rs:189` | POE2 AI 코치 | POE2 AI Coach |
| `app.tray.open` | `main.rs:185` | 코치 창 열기 | Open Coach Window |
| `app.tray.toggleOverlay` | `main.rs:186` | 오버레이 보이기/숨기기 | Show / Hide Overlay |
| `app.tray.quit` | `main.rs:187` | 종료 | Quit |
| `app.startFailed` | `main.rs:181` | POE2 AI 코치를 시작하지 못했어요 | Failed to start POE2 AI Coach |
| `app.agentFilesFailed` | `main.rs:133` | `에이전트 안내 파일을 생성하지 못했어요({dir}): {e}` | `Failed to generate agent instruction files ({dir}): {e}` |

### 3.2 Accounts, AI Runner & Chat (`accounts.rs`, `account_check.rs`, `ai.rs`, `chat.rs`, `chat/history.rs`)

| Key | File | Korean Original | English Translation |
|---|---|---|---|
| `accounts.windows.*` | `accounts.rs:73,134-154` | 5시간 / 7일 / 7일 Opus / 주간 / `{n}일` / `{n}시간` | 5h / 7d / 7d Opus / Weekly / `{n}d` / `{n}h` |
| `accounts.login.*` | `account_check.rs:341-362` | `{label}이(가) 설치되어 있지 않아요.` / 이미 로그인 창이 열려 있어요. / `로그인 창을 열지 못했어요: {e}` | `{label} is not installed.` / A sign-in window is already open. / `Could not open the sign-in window: {e}` |
| `ai.*` | `ai.rs:219-528` | 실패 / 질문이 너무 길어요 / 작업 폴더를 만들지 못했어요 / 실행하지 못했어요 / 시간 초과 / 출력을 읽지 못했어요 / 빈 응답 / 응답 없이 종료되었어요 / AI 도구를 찾지 못했어요… / AI가 답하지 못했어요… | Failed / The question is too long. / Could not create working folder / Failed to launch AI tool / Timed out / Could not read output / Empty response / Exited without a response / No AI tool found… / AI could not answer… |
| `chat.*` | `chat.rs:55-181` | 대화를 처리하고 있어요. 잠시 후 다시 시도해 주세요. / 질문을 적어 주세요. / `{label}에게 지금 물을 수 없어요.` / POE2 자료 사이트 주소만 열 수 있어요. / `주소를 열지 못했어요: {e}` | Already processing a message. Please try again in a moment. / Please enter a question. / `Cannot ask {label} right now.` / Only POE2 reference site links can be opened. / `Could not open link: {e}` |
| `chat.history.*` | `chat/history.rs:12-211` | 대화를 저장하지 못했어요. 저장 공간과 폴더 권한을 확인해 주세요. / 저장된 대화 파일을 읽을 수 없어 원본을 보존했어요… / 대화가 이 PC에 저장되지 않았어요… / 선택한 대화를 찾을 수 없어요. / 삭제할 대화를 다시 선택해 주세요. | Could not save chat history. Check available disk space and folder permissions. / Could not read the saved chat file, so the original file was preserved… / This chat was not saved to your PC… / Could not find the selected chat. / Please re-select the chat to delete. |

### 3.3 Commands, Store, Passives, Gem Sync, Guide, Hotkeys & Watch (`src-tauri/src/*.rs`)

All exact entries are keyed in [backend.en.json](./locales/backend.en.json) under:
- `commands.*` (`commands.rs:162-362`) — 16 error strings
- `store.*` (`store.rs:215,243`) — 2 error/log strings
- `passives.*` (`passives.rs:201-237`) — 3 warnings + `allocated` / `refunded`
- `gemSync.*` (`gem_sync.rs:46-86`) — 1 save error + 3 sync warnings
- `guide.*` (`guide.rs:41-347`) — 15 guide/toast/warning strings
- `hotkeys.*` (`hotkeys.rs:138-749`) — 37 hotkey registration, conflict, eval-mode reason, status, and error strings
- `watch.*` (`watch.rs:93-415`) — 29 file-watch logs, act labels, and Windows notification texts
- `gearBackend.*` (`src-tauri/src/gear.rs:95-537`) — 23 gear comparison, sync toast, dialog, and save errors

### 3.4 Core Library & CLI (`crates/coach-core/src/*.rs`, `crates/coach-cli/src/main.rs`)

All exact entries are keyed in [backend.en.json](./locales/backend.en.json) under:
- `core.buildfile.*` (`buildfile.rs:9-297`) — `.build` author, prefix, markup headings, write errors, copy suffix
- `core.comparison.*` (`comparison.rs:53-221`) — 7 deferral reasons + `Implicit · {line}`
- `core.gearErrors.*` (`gear.rs:587-616`) — 8 sync error titles + 8 hints + kept suffix
- `core.gearSync.*` (`gear_sync.rs:14-125`) — nudge title, 4 sync-method hints, level & town/hideout lines
- `core.gearView.*` (`gear_view.rs:44-651`) — verdicts, resist marks, mod table tags, slot reasons, swap diffs, upgrade priorities, AI review context headers
- `core.judge.*` (`judge.rs:198-307`) — short orb line, high-tier label, verdict summary lines, 6 evaluation notes
- `core.pob.*` (`pob.rs:37-40`) — 4 PoB decode errors
- `core.roadmap.*` (`roadmap.rs:29-37`) — 3 character tree import errors
- `core.prompts.*` (`prompts.rs:19,375-380`) — `None` orb sentinel + JSON parse errors (full AI prompts in [prompts.en.md](./prompts/prompts.en.md))
- `core.plan.*` (`plan.rs:155-649`) — 35 build-plan validation errors, warnings, and report formatting strings
- `cli.*` (`crates/coach-cli/src/main.rs:11-110`) — CLI usage help + 12 output/error messages

---

## 4. Non-Translatable Korean Parsing Patterns (Keep Intact!)

The following Korean strings in the codebase are **game client parsers**, NOT UI text. Keep them alongside their English counterparts so the app continues supporting both English (GGG/Steam) and Korean (Kakao) POE2 clients seamlessly:

| File | What It Parses | Status |
|---|---|---|
| `crates/coach-core/src/item.rs:111-132` | `LANGS[1]` (`아이템 종류:`, `접두어`, `접미어`, `고정`, `타락`, `(등급: N)`) | Already bilingual (`EN` + `KO`) |
| `crates/coach-core/src/log.rs:33-39` | `PATTERNS` Korean level-up regexes (`님이 N레벨이 되었습니다.`) | Already bilingual (`EN` + `KO`) |
| `crates/coach-core/src/orbs.rs:60-90` | `ITEM_CLASSES` mapping EN & KO class names to slots | Already bilingual (`EN` + `KO`) |
| `crates/coach-core/src/gear.rs:519-526` | `RESIST_LINES` regexes matching EN & KO resistance lines | Already bilingual (`EN` + `KO`) |
| `src-tauri/src/passives.rs:84-96` | `class_matches()` mapping Korean class names (`몽크` → `Monk`) | Already handles EN passthrough |
| `crates/coach-core/data/items.json` | Contains both `"ko"` and `"en"` for all 1,793 bases & 515 uniques | Already bilingual |
| `crates/coach-core/data/mods.json` | Contains both `"en"` and `"ko"` for all 165 stat texts | Already bilingual |

---

## 5. Technical i18n Engineering Checklist (Beyond Strings)

When wiring English support into the codebase, these **12 logic adjustments** are needed alongside the translation dictionaries:

1. **English Item Mod & Base Matching (`crates/coach-core/src/mods.rs`)** — Currently `ModData::bundled()` only indexes `s.ko` into `by_key`, and `base_of()` only checks `b.ko`. Index `s.en` in `by_key` and match `b.en` in `base_of()` so items copied from the English POE2 client resolve tiers and orb odds!
2. **English Key Item & Alias Matching (`crates/coach-core/src/judge.rs`)** — `key_item()` currently compares against `k.ko` (`name_ko`) and `base_ko`; match `en` as well when evaluating English client items, and add English entries to `ALIASES` (e.g., `"Elemental Resistances"`, `"Added Elemental Damage"`).
3. **Preserve English Lines in My Gear (`crates/coach-core/src/gear.rs`)** — `parse_pob_item()` and `from_evaluated()` currently convert English PoB bases, uniques, and modifiers into Korean (`korean_line()`, `b.ko`, `u.ko`). Make display language selectable by locale (`en` keeps English names/lines; `ko` translates to Korean).
4. **English Defensive Keywords & Base Names in Comparison (`crates/coach-core/src/comparison.rs`)** — Line 135 checks `["저항", "생명력", "보호막", "방어도", "회피"]` to prioritize defensive losses; add English equivalents `["Resistance", "Life", "Energy Shield", "Armour", "Evasion"]` (case-insensitive) and localize `current.base` (`old_base.en` vs `old_base.ko`).
5. **Gem Goal Spirit Hint & Support Aliases (`crates/coach-core/src/gem_goals.rs`)** — Line 159 checks `s.contains("정신력")` for Spirit gem hints; also match `"Spirit"` (case-insensitive) in English.
6. **Korean Particle Helpers (`particle()`, `ro()`)** — In `src/shared/gear.ts` and `crates/coach-core/src/judge.rs`, `은/는`, `이/가`, `을/를`, `으로/로` helpers are Korean-only and should be replaced by locale templates + English pluralization (`1 error` vs `2 errors`).
7. **Default Log Path & Detection (`src-tauri/src/store.rs`, `watch.rs`)** — `DEFAULT_LOG_PATH` is hardcoded to `C:\Kakaogames\Path of Exile2\logs\KakaoClient.txt`. Add standard Steam / GGG Standalone default paths (`Client.txt`) or auto-detect based on locale/installed path (`watch.rs` already checks `Client.txt` second).
8. **Locale-Aware Date/Time Formatting** — Replace hardcoded `"ko-KR"` in `src/companion/ChatSessions.tsx`, `src/companion/GemSyncStatus.tsx`, `src/overlay/GearComparison.tsx`, and `src/shared/format.ts` with active locale (`"en-US"` / `"ko-KR"`).
9. **AI Prompts & Swap Reason Length (`crates/coach-core/src/prompts.rs`)** — Switch prompts to English when locale is `en`, update `NO_ORB` to `"None"` (and sync `src/shared/format.ts`), and increase `swap.reason` JSON schema `maxLength` from `45` (Korean chars) to `80`–`90` (English chars).
10. **Build Plan Schema Localization (`plan.rs`, `build-plan.schema.json`, `agents.rs`)** — Either allow language-neutral fields (`summary`, `title`, `note`, `wanted_mods`, `base_types`, `avoid`, `tips`, `why`) alongside `*_ko` (e.g., `build-plan@3` or serde `alias`), or keep `*_ko` optional/aliased so English build plans don't trigger `NO_NAME_KO` warnings.
11. **Typography & Fonts (`src/shared/fonts.ts`, `companion.css`, `overlay.css`)** — Add a clean Latin webfont (or system-ui fallback ahead of `"Noto Sans KR"`) and set `<html lang="en">` dynamically.
12. **Language Setting Persistence (`store.rs`, `SettingsTab.tsx`)** — Add `language: "ko" | "en"` (or `"auto"`) to `Settings`, expose a language selector on `SettingsTab`, and pass locale to `coach-core` formatters / prompt builders / agent file generator.
