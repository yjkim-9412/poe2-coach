//! Files for research agents (Codex, Claude Code) in `%USERPROFILE%\POE2Coach` (spec 6.2).

use crate::Lang;
use crate::buildfile::FILE_PREFIX;
use crate::gamedata::FIND_LIMIT;
use crate::plan::FORMAT;
use std::io;
use std::path::{Path, PathBuf};

pub const PLAN_SCHEMA: &str = include_str!("../data/build-plan.schema.json");
pub const PLAN_SCHEMA_EN: &str = include_str!("../data/build-plan.schema.en.json");
pub const EXAMPLE_PLAN_EN: &str = include_str!("../data/example-plan.en.json");
pub const CLAUDE_MD_EN: &str = "Please follow AGENTS.md in this folder.\n";
pub const EXAMPLE_PLAN: &str = include_str!("../data/example-plan.json");

/// `%USERPROFILE%\POE2Coach`: a path without Hangul, easy for agents to handle.
pub fn agent_dir() -> Option<PathBuf> {
    dirs::home_dir().map(|h| h.join("POE2Coach"))
}

pub fn agents_md(cli_path: &Path) -> String {
    let cli = cli_path.display();
    if Lang::current() == Lang::En {
        return include_str!("../data/AGENTS.en.md")
            .replace("{FILE_PREFIX}", crate::buildfile::file_prefix())
            .replace("{FIND_LIMIT}", &FIND_LIMIT.to_string())
            .replace("{FORMAT}", FORMAT)
            .replace("{cli}", &cli.to_string());
    }
    format!(
        r#"# POE2 AI 코치 빌드 폴더

이 폴더는 POE2 AI 코치 앱이 읽는 빌드 폴더입니다. 사용자가 공략 빌드를 조사해 달라고 하면,
조사 결과를 아래 형식의 **빌드 계획 파일**로 `builds\` 폴더에 저장해 주세요.
앱은 이 폴더에 새 파일이 생기면 검사한 뒤 목록에 표시하고, 게임 Build Planner 가이드로 바꿉니다.

이 파일은 앱을 켤 때마다 다시 생성됩니다. 직접 수정한 내용은 유지되지 않습니다.

## 작업 순서

1. 공략을 조사합니다. 출처 URL과 기준 게임 버전(패치)을 확인합니다.
2. `builds\<짧은-영문-이름>.json`을 생성합니다(UTF-8). 예: `builds\chayula-monk-leveling.json`
3. 검사합니다:
   ```
   "{cli}" validate builds\<짧은-영문-이름>.json
   ```
4. 오류가 있으면 고치고 3을 다시 합니다. 오류가 하나도 없을 때까지 반복합니다. 경고는 고치면 좋지만 필수는 아닙니다.
5. 통과하면 사용자에게 빌드 이름, 파일 이름, 조사한 출처를 알려 줍니다.
6. 사용자가 게임에 바로 보내 달라고 하면 다음을 실행합니다(게임의 BuildPlanner 폴더에 `{FILE_PREFIX}<name>.build`를 생성합니다):
   ```
   "{cli}" export builds\<짧은-영문-이름>.json
   ```

## 규칙

- 패시브 노드와 젬은 **영어 이름이나 ID**로 입력합니다. 한국어 이름으로는 찾지 못합니다.
  `name_ko`, `note_ko` 같은 `_ko` 필드는 화면에 보이는 한국어입니다.
- 이름으로 ID를 찾을 때:
  ```
  "{cli}" find "Mystic Stance"
  ```
  줄마다 `ID<TAB>종류<TAB>영어 이름`이 나옵니다(최대 {FIND_LIMIT}개). 같은 이름의 노드가 둘 이상이면 ID를 입력합니다.
- `sources`에 조사한 URL을 적고, `patch`에 기준 게임 버전을 적습니다.
- `stages`의 레벨 구간은 1레벨부터 빈틈과 겹침 없이 잇습니다. 예: `[1, 30]`, `[31, 60]`, `[61, 100]`
- `passives`에는 그 단계의 목표 노드(주요·핵심·전직)를 **찍을 순서대로** 적습니다.
- `slots`는 엔드게임이 아니라 **그 단계에서** 쓸 장비 기준을 한국어로 작성합니다. `wanted_mods_ko`는 우선순위 순입니다.
  앱은 이 기준으로 아이템을 평가합니다.
- `wanted_stats`에는 `wanted_mods_ko`와 **같은 순서로** 거래 옵션 번호를 입력합니다. 순위마다 항목을 하나씩 만듭니다.
  - `find stat <옵션 문장>`으로 번호를 찾습니다. 예: `find stat maximum Life` → `3299347043`.
  - `stats`에 적은 번호 중 하나만 일치해도 해당 순위의 옵션으로 인정합니다. 예를 들어 "원소 저항"에는 화염·냉기·번개 저항 번호를, "물리 피해 증가"에는 해당 무기에 붙는 옵션 번호를 입력합니다.
  - `find stat` 결과의 둘째 칸이 `prefix+suffix`면 `affix`에 `"prefix"`나 `"suffix"`를 꼭 적습니다.
  - 앱은 이 번호로 옵션 등급을 확인해 강력 추천 여부를 판단하고 오브 사용 시 원하는 옵션이 붙을 확률을 계산합니다. 번호가 없으면 한국어 표현을 바탕으로 옵션을 추정합니다.
- `key_items`에는 빌드의 핵심 고유 아이템이나 베이스를 적습니다. 평가한 고유 아이템이나 일반 등급 베이스가 지정한 조건을 충족하면 앱에 "★ 강력 추천"이 표시됩니다.
  - `ref`는 영어 이름입니다. `find item <이름>`으로 검색한 뒤 두 번째 열의 값(`unique` 또는 `base`)을 `kind`에 입력합니다.
  - `why_ko`에 왜 핵심인지 한 줄, `from_stage`에 찾기 시작할 단계 번호(1부터), 베이스면 `min_item_level`을 적을 수 있습니다.
- `skills`의 `gem`은 스킬 젬, `supports`는 보조 젬입니다. 서로 바꿔 쓰면 오류입니다.
- `pob_code`에는 이 빌드의 **Path of Building 2 빌드 코드**를 넣습니다. 사용자는 같은 코드를 Solved Exile
  (https://app.solvedexile.com/poe2)과 PoB에서 그대로 열어 보고, 앱은 이 코드로 단계별 패시브 전체 경로를 가져옵니다.
  - 코드 얻는 곳: Solved Exile 빌드 화면의 Share → Copy build code, pobb.in 공유 링크 뒤에 `/raw`를 붙인 주소
    (코드 한 줄만 나옵니다), PoB2의 Import/Export → Generate.
  - 단계마다 그 단계의 트리 세트를 하나씩 두고, 트리 세트 제목을 단계의 `pob_tree`에 똑같이 적습니다.
    공략 코드에 트리 세트가 하나뿐이면 그 제목은 그 트리에 맞는 단계에만 적고, 다른 단계는 `pob_tree` 없이 목표 노드만 둡니다.
  - 현재 게임 버전의 패시브 트리로 만든 코드를 사용합니다. 예전 트리 코드는 Solved Exile이 새 트리로 바꾸라고 안내하고,
    바뀐 노드는 앱이 찾지 못합니다.
  - 코드의 직업·전직은 `ascendancy`와 같아야 합니다. 다르면 검사에서 오류가 납니다.

## 파일 형식

- `format`은 `"{FORMAT}"`입니다.
- JSON 스키마: `build-plan.schema.json` (이 폴더)
- 예시: `example-plan.json` (이 폴더). 형식을 보여주는 예시일 뿐 실제 추천 빌드가 아닙니다.

## 검사 프로그램

- 경로: `{cli}`
- `validate <파일>`: 오류가 있으면 종료 코드 1, 오류마다 위치(예: `stages[0].passives[0].node`)와 고칠 방법을 보여줍니다.
- `find <이름>`: 패시브 노드와 젬의 ID를 찾습니다.
- `find stat <옵션 문장>`: 거래 옵션 번호와 접두·접미를 찾습니다(`wanted_stats`).
- `find item <이름>`: 고유 아이템과 베이스의 영어 이름을 찾습니다(`key_items`).
- `export <파일> [--dir <폴더>]`: 게임 가이드 파일(`.build`)을 생성합니다.
"#
    )
}

pub const CLAUDE_MD: &str = "이 폴더의 AGENTS.md를 따라 주세요.\n";

/// Writes the agent guide, schema and example, and makes the `builds` folder.
pub fn write_agent_files(dir: &Path, cli_path: &Path) -> io::Result<()> {
    std::fs::create_dir_all(dir.join("builds"))?;
    std::fs::write(dir.join("AGENTS.md"), agents_md(cli_path))?;
    std::fs::write(dir.join("CLAUDE.md"), tr!(CLAUDE_MD, CLAUDE_MD_EN))?;
    std::fs::write(dir.join("build-plan.schema.json"), tr!(PLAN_SCHEMA, PLAN_SCHEMA_EN))?;
    std::fs::write(dir.join("example-plan.json"), tr!(EXAMPLE_PLAN, EXAMPLE_PLAN_EN))?;
    Ok(())
}
