import { LanguageSwitcher } from "./LanguageSwitcher";
import { isTauri } from "@tauri-apps/api/core";
import { tx, useWindowLanguage, applyLanguage, type Language } from "../shared/i18n";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { api, errorText } from "../shared/api";
import { classLevel, newestOnly, shouldShowStartLine, startLine, switchLine, SWITCH_LINE_SECONDS, undoLabel } from "../shared/characters";
import { CompassIcon } from "../shared/CompassIcon";
import { useEvent } from "../shared/useEvent";
import { actLabel } from "../shared/format";
import type { CharacterSwitched, ProgressView, RosterView, StartupNotice } from "../shared/types";
import { BuildTab } from "./BuildTab";
import { CharacterSelect } from "./CharacterSelect";
import { ChatTab } from "./ChatTab";
import { GearTab } from "./GearTab";
import { ItemsTab } from "./ItemsTab";
import { ProgressTab } from "./ProgressTab";
import { RoadmapTab } from "./RoadmapTab";
import { SettingsTab } from "./SettingsTab";

const TABS = ["build", "roadmap", "gear", "progress", "items", "chat", "settings"] as const;
type Tab = (typeof TABS)[number];

export function App() {
  const language = useWindowLanguage("companion");
  const [busy, setBusy] = useState(false);
  const [languageSaved, setLanguageSaved] = useState(false);
  const [error, setError] = useState("");
  const changeLanguage = async (next: Language) => {
    if (busy || next === language) return;
    setBusy(true);
    setLanguageSaved(false);
    setError("");
    try {
      // Vite's browser-only view can switch labels without a desktop settings store.
      if (!import.meta.env.DEV || isTauri()) await api.setLanguage(next);
      applyLanguage(next);
      setLanguageSaved(true);
    } catch (e) {
      setError(errorText(e));
    } finally {
      setBusy(false);
    }
  };
  const control = { language, busy, onChange: changeLanguage };
  const [tab, setTab] = useState<Tab>("build");
  const [progress, setProgress] = useState<ProgressView | null>(null);
  const [roster, setRoster] = useState<RosterView | null>(null);
  const [selecting, setSelecting] = useState(false);

  useEffect(() => void api.getProgress().then(setProgress), []);
  useEvent<ProgressView>("progress-changed", setProgress);

  // The roster for the character button and the selection screen; a pick on the screen is its own state, so a
  // re-read never moves it. Only the newest read is shown, so one from before a switch cannot land after it.
  const showRoster = useMemo(() => newestOnly(setRoster), []);
  const readRoster = useCallback(() => void showRoster(api.listCharacters()), [showRoster]);
  useEffect(readRoster, [readRoster, language]);
  useEvent("characters-changed", readRoster);
  useEvent("character-switched", readRoster);

  // The line under the header after a switch the player did not make, or at start-up (spec 6.3, 6.4). Ids only:
  // the names come from the roster as it is now, so a re-read after the event still shows them.
  const [line, setLine] = useState<Line | null>(null);
  const lineTimer = useRef<number | undefined>(undefined);
  const showSwitch = useCallback((s: CharacterSwitched) => {
    window.clearTimeout(lineTimer.current);
    if (s.why.kind === "manual") return setLine(null);
    setLine({ kind: "switched", switched: s });
    lineTimer.current = window.setTimeout(() => setLine(null), SWITCH_LINE_SECONDS * 1000);
  }, []);
  const showStart = useCallback((n: StartupNotice) => setLine({ kind: "start", notice: n }), []);
  useEvent("character-switched", showSwitch);
  useEvent("startup-notice", showStart);
  // Either may have been sent before this window listened.
  useEffect(() => {
    void api.takeStartupNotice().then((s) => {
      if (s.switched) showSwitch(s.switched);
      else if (s.notice) showStart(s.notice);
    });
    return () => window.clearTimeout(lineTimer.current);
  }, [showSwitch, showStart]);

  const where = progress && [progress.level ? tx("app.chips.level", { level: progress.level }) : tx("app.chips.levelUnknown"), progress.act && actLabel(progress.act)].filter(Boolean).join(" · ");

  return (
    <>
      <header className="header" inert={selecting}>
        <CompassIcon size={22} color="#E0B05A" />
        <span className="title">{tx("app.title")}</span>
        {roster && <CharacterButton roster={roster} onOpen={() => setSelecting(true)} />}
        <div className="chips">
          <span className={`chip ${progress?.logPath ? "info" : "warn"}`}>
            {progress?.logPath ? tx("app.chips.logConnected") : tx("app.chips.logDisconnected")}
          </span>
          {where && <span className="chip">{where}</span>}
        </div>
        <LanguageSwitcher {...control} />
        <span className="visually-hidden" role="status">{languageSaved && tx("settings.languageSavedNotice")}</span>
        {error && <p role="alert" className="message error">{error}</p>}
      </header>
      {line && roster && (
        <NoticeLine key={language} line={line} roster={roster} onSelect={() => setSelecting(true)} onDone={() => setLine(null)} />
      )}
      {/* Under the selection screen nothing can be reached by Tab. */}
      <div className="layout" inert={selecting}>
        <nav className="nav" aria-label={tx("app.navAriaLabel")}>
          {TABS.map((t) => (
            <button key={t} type="button" aria-current={t === tab ? "page" : undefined} onClick={() => setTab(t)}>
              {tx(`app.tabs.${t}`)}
            </button>
          ))}
        </nav>
        <main className="main">
          {tab === "build" && <BuildTab progress={progress} />}
          {tab === "roadmap" && <RoadmapTab progress={progress} onOpenBuilds={() => setTab("build")} />}
          {tab === "gear" && <GearTab onOpenSettings={() => setTab("settings")} />}
          {tab === "progress" && <ProgressTab />}
          {tab === "items" && <ItemsTab />}
          <div hidden={tab !== "chat"}>
            <ChatTab active={tab === "chat"} />
          </div>
          {tab === "settings" && <SettingsTab control={control} progress={progress} />}
        </main>
      </div>
      {selecting && roster && (
        <CharacterSelect
          roster={roster}
          onClose={() => setSelecting(false)}
          onOpenSettings={() => {
            setSelecting(false);
            setTab("settings");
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
          <span className="muted">{classLevel(cur.class, cur.level)}</span>
          {seen > 0 && <span className="new-names">{tx("app.characterButton.newNames", { count: seen })}</span>}
          <span className="muted action">{tx("app.characterButton.switchAction")}</span>
        </>
      ) : (
        <>
          <span className="name">{tx("app.characterButton.addCharacter")}</span>
          {seen > 0 && <span className="new-names">{tx("app.characterButton.newNames", { count: seen })}</span>}
        </>
      )}
    </button>
  );
}

type Line = { kind: "switched"; switched: CharacterSwitched } | { kind: "start"; notice: StartupNotice };

/**
 * "얼음워리어로 바꿨어요. …" with [번개몽크로 되돌리기] for ten seconds (spec 6.3), or the start-up line with [지금 바꾸기]
 * (spec 6.4 #5). [되돌리기] is a switch by hand: the left character's line in the log switches back again.
 */
function NoticeLine({ line, roster, onSelect, onDone }: { line: Line; roster: RosterView; onSelect: () => void; onDone: () => void }) {
  const [problem, setProblem] = useState<string | null>(null);
  const nameOf = (id: string | null) => roster.characters.find((c) => c.id === id)?.name ?? null;
  if (line.kind === "start") {
    const name = nameOf(line.notice.current);
    if (!name || !shouldShowStartLine(roster)) return null;
    return (
      <div className="notice-line start" role="status">
        <span className="text">{startLine(name)}</span>
        <button type="button" onClick={() => { onDone(); onSelect(); }}>{tx("app.noticeLine.switchNow")}</button>
      </div>
    );
  }
  const { id, from, why } = line.switched;
  const name = nameOf(id);
  if (!name || why.kind === "manual") return null;
  const left = nameOf(from);
  return (
    <div className="notice-line switched" role="status">
      <span className="text">{switchLine(name, why.kind, why.kind === "log" ? why.level : null)}</span>
      {left && from && (
        <button type="button" onClick={() => api.switchCharacter(from).then(onDone, (e) => setProblem(errorText(e)))}>
          {undoLabel(left)}
        </button>
      )}
      {problem && <span className="message error">{problem}</span>}
    </div>
  );
}
