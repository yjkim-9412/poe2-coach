import { useEffect, useState } from "react";
import { api } from "../shared/api";
import { CompassIcon } from "../shared/CompassIcon";
import { useEvent } from "../shared/useEvent";
import { actLabel } from "../shared/format";
import type { ProgressView } from "../shared/types";
import { BuildTab } from "./BuildTab";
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

  useEffect(() => void api.getProgress().then(setProgress), []);
  const [chatEpoch, setChatEpoch] = useState(0);
  useEvent("character-switched", () => setChatEpoch((n) => n + 1));
  useEvent<ProgressView>("progress-changed", setProgress);

  const where = progress && [progress.level ? `Lv. ${progress.level}` : "레벨 미확인", progress.act && actLabel(progress.act)].filter(Boolean).join(" · ");

  return (
    <>
      <header className="header">
        <CompassIcon size={22} color="#E0B05A" />
        <span className="title">POE2 AI 코치</span>
        <div className="chips">
          <span className={`chip ${progress?.logPath ? "info" : "warn"}`}>
            {progress?.logPath ? "게임 로그 연결됨" : "게임 로그 미연결"}
          </span>
          {where && <span className="chip">{where}</span>}
        </div>
      </header>
      <div className="layout">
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
            <ChatTab key={chatEpoch} active={tab === "코치에게 묻기"} />
          </div>
          {tab === "설정" && <SettingsTab progress={progress} />}
        </main>
      </div>
    </>
  );
}
