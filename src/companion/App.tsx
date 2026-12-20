import { useCallback, useEffect, useMemo, useState } from "react";
import { api } from "../shared/api";
import { newestOnly } from "../shared/characters";
import { CompassIcon } from "../shared/CompassIcon";
import { useEvent } from "../shared/useEvent";
import { actLabel } from "../shared/format";
import type { ProgressView, RosterView } from "../shared/types";
import { BuildTab } from "./BuildTab";
import { CharacterSelect } from "./CharacterSelect";
import { ChatTab } from "./ChatTab";
import { GearTab } from "./GearTab";
import { ItemsTab } from "./ItemsTab";
import { ProgressTab } from "./ProgressTab";
import { RoadmapTab } from "./RoadmapTab";
import { SettingsTab } from "./SettingsTab";

const TABS = ["빌드 가이드", "패시브 로드맵", "내 장비", "진행 기록", "아이템 평가", "코치에게 묻기", "설정"] as const;
type Tab = (typeof TABS)[number];

export function App() {
  const [tab, setTab] = useState<Tab>("빌드 가이드");
  const [progress, setProgress] = useState<ProgressView | null>(null);
  const [roster, setRoster] = useState<RosterView | null>(null);
  const [selecting, setSelecting] = useState(false);

  useEffect(() => void api.getProgress().then(setProgress), []);
  useEvent<ProgressView>("progress-changed", setProgress);

  // The roster for the character button and the selection screen; a pick on the screen is its own state, so a
  // re-read never moves it. Only the newest read is shown, so one from before a switch cannot land after it.
  const showRoster = useMemo(() => newestOnly(setRoster), []);
  const readRoster = useCallback(() => void showRoster(api.listCharacters()), [showRoster]);
  useEffect(readRoster, [readRoster]);
  useEvent("characters-changed", readRoster);
  useEvent("character-switched", readRoster);

  const where = progress && [progress.level ? `Lv. ${progress.level}` : "레벨 미확인", progress.act && actLabel(progress.act)].filter(Boolean).join(" · ");

  return (
    <>
      <header className="header" inert={selecting}>
        <CompassIcon size={22} color="#E0B05A" />
        <span className="title">POE2 AI 코치</span>
        {roster && <CharacterButton roster={roster} onOpen={() => setSelecting(true)} />}
        <div className="chips">
          <span className={`chip ${progress?.logPath ? "info" : "warn"}`}>
            {progress?.logPath ? "게임 로그 연결됨" : "게임 로그 미연결"}
          </span>
          {where && <span className="chip">{where}</span>}
        </div>
      </header>
      {/* Under the selection screen nothing can be reached by Tab. */}
      <div className="layout" inert={selecting}>
        <nav className="nav" aria-label="메뉴">
          {TABS.map((t) => (
            <button key={t} type="button" aria-current={t === tab ? "page" : undefined} onClick={() => setTab(t)}>
              {t}
            </button>
          ))}
        </nav>
        <main className="main">
          {tab === "빌드 가이드" && <BuildTab progress={progress} />}
          {tab === "패시브 로드맵" && <RoadmapTab progress={progress} onOpenBuilds={() => setTab("빌드 가이드")} />}
          {tab === "내 장비" && <GearTab onOpenSettings={() => setTab("설정")} />}
          {tab === "진행 기록" && <ProgressTab />}
          {tab === "아이템 평가" && <ItemsTab />}
          <div hidden={tab !== "코치에게 묻기"}>
            <ChatTab />
          </div>
          {tab === "설정" && <SettingsTab progress={progress} />}
        </main>
      </div>
      {selecting && roster && (
        <CharacterSelect
          roster={roster}
          onClose={() => setSelecting(false)}
          onOpenSettings={() => {
            setSelecting(false);
            setTab("설정");
          }}
        />
      )}
    </>
  );
}

/** `● 번개몽크 몽크 Lv.45 (새 이름 1) 캐릭터 선택`; "캐릭터 등록하기" while the current character has no name. */
function CharacterButton({ roster, onOpen }: { roster: RosterView; onOpen: () => void }) {
  const cur = roster.characters.find((c) => c.id === roster.current);
  const seen = roster.seen.length;
  return (
    <button type="button" className="character-button" onClick={onOpen}>
      <span className="dot" aria-hidden="true" />
      {cur?.name ? (
        <>
          <span className="name">{cur.name}</span>
          <span className="muted">{[cur.class, cur.level > 0 && `Lv.${cur.level}`].filter(Boolean).join(" ")}</span>
          {seen > 0 && <span className="new-names">새 이름 {seen}</span>}
          <span className="muted action">캐릭터 선택</span>
        </>
      ) : (
        <>
          <span className="name">캐릭터 등록하기</span>
          {seen > 0 && <span className="new-names">새 이름 {seen}</span>}
        </>
      )}
    </button>
  );
}
