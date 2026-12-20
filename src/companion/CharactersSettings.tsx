// 설정 › 캐릭터 (spec 6.3–6.6, 6.8; canvas "설정 › 캐릭터"): the characters, the names the log showed, the switch
// settings, archived characters and what the app found on this computer. Names stay on this computer.

import { useCallback, useEffect, useMemo, useState } from "react";
import { api, errorText } from "../shared/api";
import { useEvent } from "../shared/useEvent";
import { activeCharacters, autoNote, lastPlayedText, nameOf, newestOnly } from "../shared/characters";
import type { BuildEntry, CharacterCard, FoundPaths, RosterView } from "../shared/types";
import { PobFileLine } from "./PobQuestion";
import { StatusLine, type Status } from "./common";

export function CharactersSettings() {
  const [roster, setRoster] = useState<RosterView | null>(null);
  const [builds, setBuilds] = useState<BuildEntry[]>([]);
  const [found, setFound] = useState<FoundPaths | null>(null);
  const [status, setStatus] = useState<Status | null>(null);
  const [busy, setBusy] = useState(false);

  const show = useMemo(() => newestOnly(setRoster), []);
  const read = useCallback(() => void show(api.listCharacters()), [show]);
  useEffect(read, [read]);
  useEvent("characters-changed", read);
  useEvent("character-switched", read);
  useEvent("gear-changed", read);
  useEffect(() => {
    void api.listBuilds().then(setBuilds);
    void api.foundPaths().then(setFound);
  }, []);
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
      <h2 id="chars-title">캐릭터</h2>
      <p className="chars-intro muted small">빌드, PoB 파일, 진행 기록은 캐릭터마다 따로 있어요. 이름은 이 컴퓨터 밖으로 나가지 않아요.</p>

      <table className="chars-table">
        <thead>
          <tr>
            <th scope="col">캐릭터</th>
            <th scope="col">빌드</th>
            <th scope="col">PoB 파일</th>
            <th scope="col">마지막 플레이</th>
            <th scope="col">
              <span className="sr-only">동작</span>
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
        <h3>자동 전환</h3>
        <label className="check">
          <input type="checkbox" checked={roster.autoSwitch} disabled={busy}
            onChange={(e) => void run(() => api.setAutoSwitch(e.target.checked), null)} />
          로그에 다른 캐릭터가 보이면 그 캐릭터로 바꾸기
        </label>
        <label className="check">
          <input type="checkbox" checked={roster.toastOnSwitch} disabled={busy || !roster.autoSwitch}
            onChange={(e) => void run(() => api.setToastOnSwitch(e.target.checked), null)} />
          자동으로 바뀔 때 게임 위에 알리기
        </label>
        <p className="chars-note small muted">{autoNote(roster.autoSwitch)}</p>
      </div>

      {archived.length > 0 && (
        <div className="chars-box">
          <h3>보관한 캐릭터</h3>
          {archived.map((c) => (
            <div className="chars-item" key={c.id}>
              <span className="grow">
                {nameOf(c)} <span className="muted small">{[c.class, c.level > 0 && `Lv.${c.level}`].filter(Boolean).join(" ")}</span>
              </span>
              <button type="button" disabled={busy} onClick={() => void run(() => api.unarchiveCharacter(c.id), `${nameOf(c)}을(를) 되살렸어요.`)}>
                되살리기
              </button>
              <button type="button" className="danger" disabled={busy}
                onClick={() => {
                  if (window.confirm(`${nameOf(c)}의 기록을 지울까요? 되돌릴 수 없어요.`)) {
                    void run(() => api.deleteCharacter(c.id), `${nameOf(c)}의 기록을 지웠어요. 폴더는 휴지통에 있어요.`);
                  }
                }}>
                기록 지우기
              </button>
            </div>
          ))}
        </div>
      )}

      {found && <FoundOnThisComputer found={found} onFound={setFound} />}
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
        {current && <span className="dot" aria-label="지금 캐릭터" />} {nameOf(c)}
        <div className="muted small">{[c.class, c.level > 0 && `Lv.${c.level}`].filter(Boolean).join(" ")}</div>
      </th>
      <td>
        <select aria-label={`${nameOf(c)}의 빌드`} value={c.buildFile ?? ""} disabled={busy}
          onChange={(e) => e.target.value && void run(() => api.selectBuild(c.id, e.target.value), null)}>
          <option value="">빌드 고르기</option>
          {builds.filter((b) => b.errors.length === 0).map((b) => (
            <option key={b.file} value={b.file}>{b.name}</option>
          ))}
        </select>
      </td>
      <td>
        <PobFileLine key={c.id} id={c.id} pob={c.pob} stamp={c} />
      </td>
      <td className="small">{lastPlayedText(c, current, now)}</td>
      <td className="chars-actions">
        {!current && (
          <>
            <button type="button" disabled={busy} onClick={() => void run(() => api.switchCharacter(c.id), null)}>이 캐릭터로</button>
            <button type="button" disabled={busy} onClick={() => void run(() => api.archiveCharacter(c.id), `${nameOf(c)}을(를) 보관했어요.`)}>보관</button>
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
      <h3>로그에서 본 이름</h3>
      {roster.seen.map((s) => (
        <div className="chars-item" key={s.name}>
          <span className="grow">
            {s.name} <span className="muted small">{[s.class, s.level > 0 && `Lv.${s.level}`].filter(Boolean).join(" ")}</span>
          </span>
          <button type="button" disabled={busy} onClick={() => void run(() => api.registerCharacter(s.name), `${s.name}을(를) 내 캐릭터로 등록했어요.`)}>
            + 내 캐릭터로 등록
          </button>
          <button type="button" className="link" disabled={busy} onClick={() => void run(() => api.hideName(s.name), null)}>숨기기</button>
        </div>
      ))}
      {roster.seen.length === 0 && <p className="muted small">새로 본 이름이 없어요.</p>}
      {roster.hiddenCount > 0 && (
        <p className="small muted">
          숨긴 이름 {roster.hiddenCount}개 ·{" "}
          <button type="button" className="link" disabled={busy} onClick={() => void run(() => api.showHiddenNames(), null)}>다시 보기</button>
        </p>
      )}
      {roster.seen.length === 0 && (
        <form className="chars-manual" onSubmit={(e) => {
          e.preventDefault();
          const name = manual.name.trim();
          if (name) void run(() => api.registerManual(name, manual.cls.trim(), Number(manual.level) || 1), `${name}을(를) 등록했어요.`);
        }}>
          <label>이름 <input value={manual.name} onChange={(e) => setManual({ ...manual, name: e.target.value })} /></label>
          <label>직업 <input value={manual.cls} onChange={(e) => setManual({ ...manual, cls: e.target.value })} /></label>
          <label>레벨 <input type="number" min={1} max={100} value={manual.level} onChange={(e) => setManual({ ...manual, level: e.target.value })} /></label>
          <button type="submit" disabled={busy || !manual.name.trim()}>직접 적어서 등록</button>
        </form>
      )}
    </div>
  );
}

const FOUND_ROWS: [keyof FoundPaths, string][] = [
  ["log", "게임 로그"],
  ["pobBuilds", "PoB 빌드 폴더"],
  ["buildPlanner", "빌드 플래너"],
  ["builds", "에이전트 빌드 폴더"],
];

/** "이 컴퓨터에서 자동으로 찾은 것" (spec 6.8): four lines; the log has [다시 찾기] and, when missing, [직접 고르기]. */
function FoundOnThisComputer({ found, onFound }: { found: FoundPaths; onFound: (f: FoundPaths) => void }) {
  const [status, setStatus] = useState<Status | null>(null);
  const act = (p: Promise<unknown>) => p.then(() => api.foundPaths().then(onFound), (e) => setStatus({ ok: false, text: errorText(e) }));
  return (
    <div className="chars-box">
      <h3>이 컴퓨터에서 자동으로 찾은 것</h3>
      <table className="chars-found">
        <tbody>
          {FOUND_ROWS.map(([key, label]) => (
            <tr key={key}>
              <th scope="row">{label}</th>
              <td className={found[key] ? "found-yes" : "found-no"}>{found[key] ? "찾음" : "못 찾음"}</td>
              <td className="path mono small">{found[key] ?? ""}</td>
              <td>
                {key === "log" && (
                  <>
                    <button type="button" className="link" onClick={() => void act(api.refindLog())}>다시 찾기</button>
                    {!found.log && (
                      <>
                        {" · "}
                        <button type="button" className="link" onClick={() => void act(api.chooseLogFile())}>직접 고르기</button>
                      </>
                    )}
                  </>
                )}
                {key === "pobBuilds" && !found.pobBuilds && <span className="muted small">캐릭터 줄의 [파일 고르기]로 골라요</span>}
              </td>
            </tr>
          ))}
        </tbody>
      </table>
      <StatusLine status={status} />
    </div>
  );
}
