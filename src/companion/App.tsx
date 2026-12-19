import { useEffect, useState } from "react";
import { api, onEvent } from "../shared/api";
import { actLabel } from "../shared/format";
import type { ProgressView } from "../shared/types";
import { BuildTab } from "./BuildTab";
import { ItemsTab } from "./ItemsTab";
import { ProgressTab } from "./ProgressTab";
import { SettingsTab } from "./SettingsTab";

const TABS = ["빌드 가이드", "진행 기록", "아이템 평가", "코치에게 묻기", "설정"] as const;
type Tab = (typeof TABS)[number];

function CompassIcon() {
  return (
    <svg aria-hidden="true" width="22" height="22" viewBox="0 0 24 24" fill="none" stroke="#E0B05A" strokeWidth="2"
      strokeLinecap="round" strokeLinejoin="round">
      <circle cx="12" cy="12" r="9" />
      <path d="M15.5 8.5 L13.5 13.5 L8.5 15.5 L10.5 10.5 Z" />
    </svg>
  );
}

function Coming({ what }: { what: string }) {
  return <p className="muted">{what}은(는) 곧 열려요.</p>;
}

export function App() {
  const [tab, setTab] = useState<Tab>("빌드 가이드");
  const [progress, setProgress] = useState<ProgressView | null>(null);

  useEffect(() => {
    void api.getProgress().then(setProgress);
    const stop = onEvent<ProgressView>("progress-changed", setProgress);
    return () => void stop.then((s) => s());
  }, []);

  const where = progress && [progress.level ? `Lv. ${progress.level}` : "레벨 미확인", progress.act && actLabel(progress.act)].filter(Boolean).join(" · ");

  return (
    <>
      <header className="header">
        <CompassIcon />
        <span className="title">POE2 AI 코치</span>
        <div className="chips">
          <span className={`chip ${progress?.logFound ? "info" : "warn"}`}>
            {progress?.logFound ? "게임 로그 연결됨" : "게임 로그를 못 찾았어요"}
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
          {tab === "진행 기록" && <ProgressTab />}
          {tab === "아이템 평가" && <ItemsTab />}
          {tab === "코치에게 묻기" && <Coming what="코치에게 묻기" />}
          {tab === "설정" && <SettingsTab progress={progress} />}
        </main>
      </div>
    </>
  );
}
