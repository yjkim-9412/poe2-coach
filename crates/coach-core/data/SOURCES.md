# 게임 데이터 출처

`node tools/gen-data.mjs`로 만든다. 직접 고치지 않는다.

- https://raw.githubusercontent.com/grindinggear/poe2-skilltree-export/73854d1d3484e99dac5a4f82f3b6e0ab9ee45c18/data.json
  - 커밋 날짜 2026-12-11T00:09:41Z
- https://raw.githubusercontent.com/PathOfBuildingCommunity/PathOfBuilding-PoE2/c66aecf411e11534928c9c01173d7fd8c8769c86/src/Data/Gems.lua
  - 커밋 날짜 2026-12-18T21:26:35Z

생성: 2026-12-19T06:31:29.871Z · 패시브 5421개, 젬 1243개, 전직 27개

## 오브 규칙표 `orbs.json` (손으로 씀)

- 2026-12-19에 poe2db.tw/kr 각 오브 페이지의 게임 설명(og:description)을 보고 적었다. 항목마다 `source_url`이 있다.
- 쓸 수 있는 등급과 빈자리 조건은 그 설명과 PoE2 규칙(희귀 접두·접미 3/3, 마법 1/1)으로 정했다. 리그마다 바뀔 수 있으니 패치 때 다시 본다.
