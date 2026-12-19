//! Files for research agents (Codex, Claude Code) in `%USERPROFILE%\POE2Coach` (spec 6.2).

use crate::buildfile::FILE_PREFIX;
use crate::gamedata::FIND_LIMIT;
use crate::plan::FORMAT;
use std::io;
use std::path::{Path, PathBuf};

pub const PLAN_SCHEMA: &str = include_str!("../data/build-plan.schema.json");
pub const EXAMPLE_PLAN: &str = include_str!("../data/example-plan.json");

/// `%USERPROFILE%\POE2Coach`: a path without Hangul, easy for agents to handle.
pub fn agent_dir() -> Option<PathBuf> {
    dirs::home_dir().map(|h| h.join("POE2Coach"))
}

pub fn agents_md(cli_path: &Path) -> String {
    let cli = cli_path.display();
    format!(
        r#"# POE2 AI 코치 빌드 폴더

이 폴더는 POE2 AI 코치 앱이 읽는 빌드 폴더입니다. 사용자가 공략 빌드를 조사해 달라고 하면,
조사 결과를 아래 형식의 **빌드 계획 파일**로 `builds\` 폴더에 써 주세요.
앱은 이 폴더를 지켜보다가 새 파일을 검사해서 목록에 보여주고, 게임 Build Planner 가이드로 바꿉니다.

이 파일은 앱이 켤 때마다 다시 씁니다. 고치지 마세요.

## 작업 순서

1. 공략을 조사합니다. 출처 URL과 기준 게임 버전(패치)을 확인합니다.
2. `builds\<짧은-영문-이름>.json`을 씁니다(UTF-8). 예: `builds\chayula-monk-leveling.json`
3. 검사합니다:
   ```
   "{cli}" validate builds\<짧은-영문-이름>.json
   ```
4. 오류가 있으면 고치고 3을 다시 합니다. 오류가 하나도 없을 때까지 반복합니다. 경고는 고치면 좋지만 필수는 아닙니다.
5. 통과하면 사용자에게 빌드 이름, 파일 이름, 조사한 출처를 알려 줍니다.
6. 사용자가 게임에 바로 보내 달라고 하면 다음을 실행합니다(게임의 BuildPlanner 폴더에 `{FILE_PREFIX}<name>.build`를 씁니다):
   ```
   "{cli}" export builds\<짧은-영문-이름>.json
   ```

## 규칙

- 패시브 노드와 젬은 **영어 이름이나 ID**로 씁니다. 한국어 이름으로는 찾지 못합니다.
  `name_ko`, `note_ko` 같은 `_ko` 필드는 화면에 보이는 한국어입니다.
- 이름으로 ID를 찾을 때:
  ```
  "{cli}" find "Mystic Stance"
  ```
  줄마다 `ID<TAB>종류<TAB>영어 이름`이 나옵니다(최대 {FIND_LIMIT}개). 같은 이름의 노드가 둘 이상이면 ID를 씁니다.
- `sources`에 조사한 URL을 적고, `patch`에 기준 게임 버전을 적습니다.
- `stages`의 레벨 구간은 1레벨부터 빈틈과 겹침 없이 잇습니다. 예: `[1, 30]`, `[31, 60]`, `[61, 100]`
- `passives`에는 그 단계의 목표 주요 노드(특출·핵심·전직)를 **찍을 순서대로** 적습니다.
- `slots`는 엔드게임이 아니라 **그 단계에서** 쓸 장비 기준을 한국어로 씁니다. `wanted_mods_ko`는 우선순위 순입니다.
  앱의 아이템 평가가 이 기준을 씁니다.
- `skills`의 `gem`은 스킬 젬, `supports`는 보조 젬입니다. 서로 바꿔 쓰면 오류입니다.
- `pob_code`에는 이 빌드의 **Path of Building 2 빌드 코드**를 넣습니다. 사용자는 같은 코드를 Solved Exile
  (https://app.solvedexile.com/poe2)과 PoB에서 그대로 열어 보고, 앱은 이 코드로 단계별 패시브 전체 경로를 가져옵니다.
  - 코드 얻는 곳: Solved Exile 빌드 화면의 Share → Copy build code, pobb.in 공유 링크 뒤에 `/raw`를 붙인 주소
    (코드 한 줄만 나옵니다), PoB2의 Import/Export → Generate.
  - 단계마다 그 단계의 트리 세트를 하나씩 두고, 트리 세트 제목을 단계의 `pob_tree`에 똑같이 적습니다.
    공략 코드에 트리 세트가 하나뿐이면 그 제목은 그 트리에 맞는 단계에만 적고, 다른 단계는 `pob_tree` 없이 목표 노드만 둡니다.
  - 지금 게임의 패시브 트리로 만든 코드를 씁니다. 예전 트리 코드는 Solved Exile가 새 트리로 바꾸라고 안내하고,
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
- `export <파일> [--dir <폴더>]`: 게임 가이드 파일(`.build`)을 씁니다.
"#
    )
}

pub const CLAUDE_MD: &str = "이 폴더의 AGENTS.md를 따르세요.\n";

/// Writes the agent guide, schema and example, and makes the `builds` folder.
pub fn write_agent_files(dir: &Path, cli_path: &Path) -> io::Result<()> {
    std::fs::create_dir_all(dir.join("builds"))?;
    std::fs::write(dir.join("AGENTS.md"), agents_md(cli_path))?;
    std::fs::write(dir.join("CLAUDE.md"), CLAUDE_MD)?;
    std::fs::write(dir.join("build-plan.schema.json"), PLAN_SCHEMA)?;
    std::fs::write(dir.join("example-plan.json"), EXAMPLE_PLAN)?;
    Ok(())
}
