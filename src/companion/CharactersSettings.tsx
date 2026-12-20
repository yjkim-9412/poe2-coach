// 설정 › 캐릭터 (spec 6.3–6.6, 6.8; canvas "설정 › 캐릭터"): the characters, the names the log showed, the switch
// settings, archived characters and what the app found on this computer. Names stay on this computer.

import { useCallback, useEffect, useMemo, useState } from "react";
import { tx, useLanguage } from "../shared/i18n";
import { api, errorText } from "../shared/api";
import { useEvent } from "../shared/useEvent";
import { activeCharacters, autoNote, classLevel, lastPlayedText, nameOf, newestOnly, nameParams } from "../shared/characters";
import type { BuildEntry, CharacterCard, FoundPaths, RosterView } from "../shared/types";
import { PobFileLine } from "./PobQuestion";
import { StatusLine, type Status } from "./common";

type LogPicker = { onLogChosen: (path: string) => void };

export function CharactersSettings({ onLogChosen }: LogPicker) {
  const language = useLanguage();
  const [roster, setRoster] = useState<RosterView | null>(null);
  const [builds, setBuilds] = useState<BuildEntry[]>([]);
  const [found, setFound] = useState<FoundPaths | null>(null);
  const [status, setStatus] = useState<Status | null>(null);
  const [busy, setBusy] = useState(false);

  const show = useMemo(() => newestOnly(setRoster), []);
  const read = useCallback(() => void show(api.listCharacters()), [show]);
  useEffect(read, [read, language]);
  useEvent("characters-changed", read);
  useEvent("character-switched", read);
  useEvent("gear-changed", read);
  useEffect(() => {
    setStatus(null);
    void api.listBuilds().then(setBuilds);
    void api.foundPaths().then(setFound);
  }, [language]);
  useEvent("builds-changed", () => void api.listBuilds().then(setBuilds));

  /** Runs one button's command; `ok` is the line shown after it. Every change comes back by `characters-changed`. */
  const run = async (action: () => Promise<unknown>, ok: string | null) => {
    setBusy(true);
    try {
      await action();
      setStatus(ok ? { ok: true, text: ok } : null);
    } catch (e) {
      setStatus({ ok: false, text: errorText(e) });
    } finally {
      setBusy(false);
      read();
    }
  };

  if (!roster) return null;
  const active = activeCharacters(roster);
  const archived = roster.characters.filter((c) => c.archived);
  const now = Date.now();

  return (
    <section className="panel chars" aria-labelledby="chars-title">
      <h2 id="chars-title">{tx("characters.settings.heading")}</h2>
      <p className="chars-intro muted small">{tx("characters.settings.intro")}</p>

      <table className="chars-table">
        <thead>
          <tr>
            <th scope="col">{tx("characters.settings.colCharacter")}</th>
            <th scope="col">{tx("characters.settings.colBuild")}</th>
            <th scope="col">{tx("characters.settings.colPobFile")}</th>
            <th scope="col">{tx("characters.settings.colLastPlayed")}</th>
            <th scope="col">
              <span className="sr-only">{tx("characters.settings.colActions")}</span>
            </th>
          </tr>
        </thead>
        <tbody>
          {active.map((c) => (
            <CharacterRow key={c.id} c={c} roster={roster} builds={builds} now={now} busy={busy} run={run} />
          ))}
        </tbody>
      </table>

      <SeenNames roster={roster} busy={busy} run={run} />

      <div className="chars-box">
        <h3>{tx("characters.settings.autoSwitchHeading")}</h3>
        <label className="check">
          <input type="checkbox" checked={roster.autoSwitch} disabled={busy}
            onChange={(e) => void run(() => api.setAutoSwitch(e.target.checked), null)} />
          {tx("characters.settings.autoSwitchLabel")}
        </label>
        <label className="check">
          <input type="checkbox" checked={roster.toastOnSwitch} disabled={busy || !roster.autoSwitch}
            onChange={(e) => void run(() => api.setToastOnSwitch(e.target.checked), null)} />
          {tx("characters.settings.autoSwitchOverlayLabel")}
        </label>
        <p className="chars-note small muted">{autoNote(roster.autoSwitch)}</p>
      </div>

      {archived.length > 0 && (
        <div className="chars-box">
          <h3>{tx("characters.settings.archivedHeading")}</h3>
          {archived.map((c) => (
            <div className="chars-item" key={c.id}>
              <span className="grow">
                {nameOf(c)} <span className="muted small">{classLevel(c.class, c.level)}</span>
              </span>
              <button type="button" disabled={busy} onClick={() => void run(() => api.unarchiveCharacter(c.id), tx("characters.settings.restoredNotice", nameParams(nameOf(c))))}>
                {tx("characters.settings.restoreButton")}
              </button>
              <button type="button" className="danger" disabled={busy}
                onClick={() => {
                  if (window.confirm(tx("characters.settings.deleteConfirm", { name: nameOf(c) }))) {
                    void run(() => api.deleteCharacter(c.id), tx("characters.settings.deletedNotice", { name: nameOf(c) }));
                  }
                }}>
                {tx("characters.settings.deleteRecordsButton")}
              </button>
            </div>
          ))}
        </div>
      )}

      {found && <FoundOnThisComputer key={language} onLogChosen={onLogChosen} found={found} onFound={setFound} />}
      <StatusLine status={status} />
    </section>
  );
}

type Run = (action: () => Promise<unknown>, ok: string | null) => Promise<void>;

function CharacterRow({ c, roster, builds, now, busy, run }: {
  c: CharacterCard; roster: RosterView; builds: BuildEntry[]; now: number; busy: boolean; run: Run;
}) {
  const current = c.id === roster.current;
  return (
    <tr aria-current={current ? "true" : undefined}>
      <th scope="row">
        {current && <span className="dot" aria-label={tx("characters.settings.activeDotAria")} />} {nameOf(c)}
        <div className="muted small">{classLevel(c.class, c.level)}</div>
      </th>
      <td>
        <select aria-label={tx("characters.settings.buildSelectAria", { name: nameOf(c) })} value={c.buildFile ?? ""} disabled={busy}
          onChange={(e) => e.target.value && void run(() => api.selectBuild(c.id, e.target.value), null)}>
          <option value="">{tx("characters.settings.chooseBuildPlaceholder")}</option>
          {builds.filter((b) => b.errors.length === 0).map((b) => (
            <option key={b.file} value={b.file}>{b.name}</option>
          ))}
        </select>
      </td>
      <td>
        <PobFileLine key={c.id} id={c.id} pob={c.pob} stamp={`${c.pob.state}:${c.pob.fileName ?? ""}`} />
      </td>
      <td className="small">{lastPlayedText(c, current, now)}</td>
      <td className="chars-actions">
        {!current && (
          <>
            <button type="button" disabled={busy} onClick={() => void run(() => api.switchCharacter(c.id), null)}>{tx("characters.switchButton")}</button>
            <button type="button" disabled={busy} onClick={() => void run(() => api.archiveCharacter(c.id), tx("characters.settings.archivedNotice", nameParams(nameOf(c))))}>{tx("characters.settings.archiveButton")}</button>
          </>
        )}
      </td>
    </tr>
  );
}

/** "로그에서 본 이름" (spec 6.5): register or hide; [직접 적어서 등록] only while the log has shown no name. */
function SeenNames({ roster, busy, run }: { roster: RosterView; busy: boolean; run: Run }) {
  const [manual, setManual] = useState({ name: "", cls: "", level: "1" });
  return (
    <div className="chars-box">
      <h3>{tx("characters.settings.seenHeading")}</h3>
      {roster.seen.map((s) => (
        <div className="chars-item" key={s.name}>
          <span className="grow">
            {s.name} <span className="muted small">{classLevel(s.class, s.level)}</span>
          </span>
          <button type="button" disabled={busy} onClick={() => void run(() => api.registerCharacter(s.name), tx("characters.settings.registeredNotice", nameParams(s.name)))}>
            {tx("characters.settings.registerButton")}
          </button>
          <button type="button" className="link" disabled={busy} onClick={() => void run(() => api.hideName(s.name), null)}>{tx("characters.settings.hideButton")}</button>
        </div>
      ))}
      {roster.seen.length === 0 && <p className="muted small">{tx("characters.settings.noSeenNames")}</p>}
      {roster.hiddenCount > 0 && (
        <p className="small muted">
          {tx("characters.settings.hiddenCount", { count: roster.hiddenCount })} ·{" "}
          <button type="button" className="link" disabled={busy} onClick={() => void run(() => api.showHiddenNames(), null)}>{tx("characters.settings.showHiddenButton")}</button>
        </p>
      )}
      {roster.seen.length === 0 && (
        <form className="chars-manual" onSubmit={(e) => {
          e.preventDefault();
          const name = manual.name.trim();
          if (name) void run(() => api.registerManual(name, manual.cls.trim(), Number(manual.level) || 1), tx("characters.settings.manualAddedNotice", nameParams(name)));
        }}>
          <label>{tx("characters.settings.manualNameLabel")} <input value={manual.name} onChange={(e) => setManual({ ...manual, name: e.target.value })} /></label>
          <label>{tx("characters.settings.manualClassLabel")} <input value={manual.cls} onChange={(e) => setManual({ ...manual, cls: e.target.value })} /></label>
          <label>{tx("characters.settings.manualLevelLabel")} <input type="number" min={1} max={100} value={manual.level} onChange={(e) => setManual({ ...manual, level: e.target.value })} /></label>
          <button type="submit" disabled={busy || !manual.name.trim()}>{tx("characters.settings.manualSubmitButton")}</button>
        </form>
      )}
    </div>
  );
}

const FOUND_ROWS = ["log", "pobBuilds", "buildPlanner", "builds"] as const;

/** "이 컴퓨터에서 자동으로 찾은 것" (spec 6.8): four lines; the log has [다시 찾기] and, when missing, [직접 고르기]. */
function FoundOnThisComputer({ found, onFound, onLogChosen }: LogPicker & { found: FoundPaths; onFound: (f: FoundPaths) => void }) {
  const [status, setStatus] = useState<Status | null>(null);
  const find = async (browse: boolean) => {
    setStatus(null);
    try {
      if (browse) {
        const path = await api.chooseLogFile();
        if (!path) return;
        onLogChosen(path);
      }
      onFound(await (browse ? api.foundPaths() : api.refindLog()));
    } catch (e) {
      setStatus({ ok: false, text: errorText(e) });
    }
  };
  return (
    <div className="chars-box">
      <h3>{tx("characters.settings.foundHeading")}</h3>
      <table className="chars-found">
        <tbody>
          {FOUND_ROWS.map((key) => (
            <tr key={key}>
              <th scope="row">{tx(`characters.settings.foundLabels.${key}`)}</th>
              <td className={found[key] ? "found-yes" : "found-no"}>{found[key] ? tx("characters.settings.foundYes") : tx("characters.settings.foundNo")}</td>
              <td className="path mono small">{found[key] ?? ""}</td>
              <td>
                {key === "log" && (
                  <>
                    <button type="button" className="link" onClick={() => void find(false)}>{tx("characters.settings.refindButton")}</button>
                    {!found.log && (
                      <>
                        {" · "}
                        <button type="button" className="link" onClick={() => void find(true)}>{tx("characters.settings.browseButton")}</button>
                      </>
                    )}
                  </>
                )}
                {key === "pobBuilds" && !found.pobBuilds && <span className="muted small">{tx("characters.settings.pobBuildsHint")}</span>}
              </td>
            </tr>
          ))}
        </tbody>
      </table>
      <StatusLine status={status} />
    </div>
  );
}
