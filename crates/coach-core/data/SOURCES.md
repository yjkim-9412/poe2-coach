# 게임 데이터 출처

`node tools/gen-data.mjs`로 만든다. 직접 고치지 않는다.

- https://raw.githubusercontent.com/grindinggear/poe2-skilltree-export/73854d1d3484e99dac5a4f82f3b6e0ab9ee45c18/data.json
  - 커밋 날짜 2026-12-11T00:09:41Z
- https://raw.githubusercontent.com/PathOfBuildingCommunity/PathOfBuilding-PoE2/c66aecf411e11534928c9c01173d7fd8c8769c86/src/Data/Gems.lua
  - 커밋 날짜 2026-12-18T21:26:35Z

생성: 2026-12-20T12:37:32.075Z · 패시브 5421개, 젬 1243개, 전직 27개

## 오브 규칙표 `orbs.json` (손으로 씀)

- 2026-12-19에 poe2db.tw/kr 각 오브 페이지의 게임 설명(og:description)을 보고 적었다. 항목마다 `source_url`이 있다.
- 쓸 수 있는 등급과 빈자리 조건은 그 설명과 PoE2 규칙(희귀 접두·접미 3/3, 마법 1/1)으로 정했다. 리그마다 바뀔 수 있으니 패치 때 다시 본다.

## 아이템 옵션 데이터 `mods.json`, `items.json`

`node tools/gen-mods.mjs`로 만든다. 직접 고치지 않는다.

- Exiled Exchange 2 (MIT): https://raw.githubusercontent.com/Kvan7/Exiled-Exchange-2/153d8ecf23a97d9e053d5af62962456b66f603e9/renderer/public/data/ko/stats.ndjson, items.ndjson
  - 커밋 날짜 2026-12-17T22:45:19Z
- Path of Building PoE2 (MIT): https://raw.githubusercontent.com/PathOfBuildingCommunity/PathOfBuilding-PoE2/f93da0d23ceea20f757e762d9d25cc8d271dc72f/src/Data/ModItem.lua, Bases/*.lua
  - 커밋 날짜 2026-12-19T23:14:28Z
- poe2db.tw 아이템 종류별 옵션 가중치(DropChance), 2026-12-20에 받음.
  - CC BY-NC-SA 3.0. Krakenbul의 커뮤니티 추정치다(https://poe2db.tw/us/weightings). 개인용이고 상업적으로 쓰지 않는다.
  - 페이지 48개. 가중치 페이지가 없는 종류(옵션 수로 셈): Shields_str, Shields_str_dex, Shields_str_int, Boots_str_dex_int, Gloves_str_dex_int, Helmets_str_dex_int

옵션 1312개, 베이스 1793개, 고유 515개, 한국어 문장 165개.
한국어 문장이 없는 거래 번호 0개, 가중치와 잇지 못한 poe2db 줄 0개, 접두·접미 양쪽에 있는 번호 6개,
한국어 이름이 없어 뺀 베이스 59개, 가중치 페이지를 정할 수 없어 뺀 베이스 2개.
