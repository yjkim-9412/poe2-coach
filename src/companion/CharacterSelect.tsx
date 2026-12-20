// The character selection screen (spec 6.7): it covers the whole window, like a game's character select.
// 카드로 고르기 picks a card for the preview only; [이 캐릭터로 시작] switches. 표로 비교 is the same screen's second view.

import { useEffect, useRef, useState } from "react";
import { tx, useLanguage } from "../shared/i18n";
import { api, errorText } from "../shared/api";
import { activeCharacters, compareRows, selectView, type CardView } from "../shared/characters";
import { ClassArt } from "../shared/ClassArt";
import { CompassIcon } from "../shared/CompassIcon";
import { agoText } from "../shared/gear";
import type { RosterView } from "../shared/types";
import { StatusLine, type Status } from "./common";
import { PobQuestion } from "./PobQuestion";

type View = "cards" | "table";

export function CharacterSelect({
  roster,
  onClose,
  onOpenSettings,
}: {
  roster: RosterView;
  onClose: () => void;
  /** 캐릭터 관리: settings › 캐릭터. */
  onOpenSettings: () => void;
}) {
  const language = useLanguage();
  const [view, setView] = useState<View>("cards");
  const [pick, setPick] = useState<string | null>(null);
  const [status, setStatus] = useState<Status | null>(null);
  const [busy, setBusy] = useState(false);
  const root = useRef<HTMLDivElement>(null);
  useEffect(() => root.current?.focus(), []);

  useEffect(() => setStatus(null), [language]);
  const select = selectView(roster, pick);
  const archived = roster.characters.length - activeCharacters(roster).length;

  const run = async (action: () => Promise<void>) => {
    setBusy(true);
    setStatus(null);
    try {
      await action();
    } catch (e) {
      setStatus({ ok: false, text: errorText(e) });
    } finally {
      setBusy(false);
    }
  };
  const start = (id: string) =>
    run(async () => {
      await api.switchCharacter(id);
      onClose();
    });
  const register = (name: string) =>
    run(async () => {
      // The new character's preview shows at once, with its PoB question (spec 6.5).
      setPick(await api.registerCharacter(name));
    });

  return (
    <div
      className="select-screen"
      role="dialog"
      aria-modal="true"
      aria-label={tx("characters.select.dialogAria")}
      tabIndex={-1}
      ref={root}
      onKeyDown={(e) => e.key === "Escape" && onClose()}
    >
      <div className="select-bar">
        <CompassIcon size={22} color="#E0B05A" />
        <span className="title">{tx("app.title")}</span>
        <div role="group" aria-label={tx("characters.select.viewGroupAria")} className="seg-group">
          <button type="button" aria-pressed={view === "cards"} onClick={() => setView("cards")}>
            {tx("characters.select.viewCards")}
          </button>
          <button type="button" aria-pressed={view === "table"} onClick={() => setView("table")}>
            {tx("characters.select.viewTable")}
          </button>
        </div>
        <button type="button" className="select-close" onClick={onClose}>
          {tx("app.close")}
        </button>
      </div>

      {view === "cards" ? (
        <div className="select-body">
          <section aria-label={tx("characters.select.listAria")} className="select-list">
            <h1 className="select-title">{tx("characters.select.title")}</h1>
            <p className="muted">{tx("characters.select.cardsSubtitle")}</p>
            {select.cards.map((c) => (
              <button
                key={c.id}
                type="button"
                className="plate"
                aria-pressed={c.id === select.preview?.id}
                onClick={() => setPick(c.id)}
              >
                <ClassArt art={c.art} size={64} />
                <span className="plate-text">
                  <span className="plate-name">{c.name}</span>
                  <span className="plate-line">{c.line}</span>
                  <span className="small muted">{c.build}</span>
                </span>
                <span className="plate-side">
                  {c.isCurrent ? <span className="badge-now">{tx("characters.activeBadge")}</span> : <span>{c.lastLine}</span>}
                </span>
              </button>
            ))}
            <SeenNames roster={roster} busy={busy} onRegister={register} />
            <p className="small dim">
              {tx("characters.select.partyNote")} ·{" "}
              <button type="button" className="link" onClick={onOpenSettings}>
                {tx("characters.select.manageLink")}
              </button>
              {archived > 0 && " · " + tx("characters.select.archivedCount", { count: archived })}
            </p>
          </section>

          {select.preview && (
            <Preview
              card={select.preview}
              pobStamp={pobStamp(roster, select.preview.id)}
              startLabel={select.startLabel}
              canStart={select.canStart && !busy}
              onStart={() => select.preview && void start(select.preview.id)}
            />
          )}
        </div>
      ) : (
        <main className="select-compare">
          <h1 className="select-title">{tx("characters.select.title")}</h1>
          <p className="muted">{tx("characters.select.tableSubtitle")}</p>
          <CompareTable roster={roster} cards={select.cards} busy={busy} onStart={(id) => void start(id)} />
          {archived > 0 && (
            <p className="small muted">
              {tx("characters.select.archivedHiddenNote", { count: archived })} ·{" "}
              <button type="button" className="link" onClick={onOpenSettings}>
                {tx("characters.select.manageLink")}
              </button>
            </p>
          )}
        </main>
      )}
      <div className="select-status">
        <StatusLine status={status} />
      </div>
    </div>
  );
}

function SeenNames({ roster, busy, onRegister }: { roster: RosterView; busy: boolean; onRegister: (name: string) => void }) {
  if (roster.seen.length === 0) return null;
  return (
    <div className="seen">
      <p className="small muted">{tx("characters.select.seenHeading")}</p>
      {roster.seen.map((s) => (
        <div key={s.name} className="seen-row">
          <span className="class-art emblem seen-plus" style={{ width: 44, height: 44 }} aria-hidden="true">
            <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="#B3AA97" strokeWidth="2">
              <path d="M12 5v14M5 12h14" />
            </svg>
          </span>
          <span className="grow">
            <b>{s.name}</b>{" "}
            <span className="muted">
              · {[s.class ?? tx("characters.classUnknown"), s.level > 0 ? tx("characters.level", { level: s.level }) : null, agoText(s.at)].filter(Boolean).join(" · ")}
            </span>
          </span>
          <button type="button" className="accent" disabled={busy} onClick={() => onRegister(s.name)}>
            {tx("characters.select.registerShort")}
          </button>
        </div>
      ))}
    </div>
  );
}

function Preview({
  card,
  pobStamp,
  startLabel,
  canStart,
  onStart,
}: {
  card: CardView;
  /** The character's PoB line: when it changes, the question is read again. */
  pobStamp: string;
  startLabel: string;
  canStart: boolean;
  onStart: () => void;
}) {
  return (
    <section aria-label={tx("characters.select.previewAria")} className="preview">
      <div className="preview-head">
        <ClassArt art={card.art} size={144} whole />
        <div className="grow">
          <h2 className="preview-name">{card.name}</h2>
          <p className="preview-line">{card.line}</p>
          <p className="small muted">
            {[card.lastLine, card.deaths !== null && tx("characters.select.deathsThisStage", { count: card.deaths })].filter(Boolean).join(" · ")}
          </p>
        </div>
      </div>

      <div className="preview-card">
        <span className="small muted">{tx("characters.select.selectedBuild")}</span>
        <span className="preview-build">{card.build}</span>
        {card.next && <span className="muted">{tx("characters.select.nextTarget", { target: card.next })}</span>}
      </div>

      <div className="preview-bars">
        {card.bars.map((b) => (
          <div key={b.label} className="preview-bar">
            <div className="preview-bar-head">
              <span>{b.label}</span>
              <span className="muted">{b.text}</span>
            </div>
            <div className="bar" role="img" aria-label={b.aria}>
              <span style={{ width: `${b.pct}%` }} />
            </div>
          </div>
        ))}
      </div>

      <PobQuestion key={card.id} id={card.id} stamp={pobStamp} />

      <div className="preview-start">
        <button type="button" className="primary start" disabled={!canStart} onClick={onStart}>
          {startLabel}
        </button>
        <span className="small muted">{tx("characters.select.autoSwitchHint")}</span>
      </div>
    </section>
  );
}

function CompareTable({
  roster,
  cards,
  busy,
  onStart,
}: {
  roster: RosterView;
  cards: CardView[];
  busy: boolean;
  onStart: (id: string) => void;
}) {
  const rows = compareRows(roster);
  return (
    <div className="table-wrap">
      <table className="compare">
        <thead>
          <tr>
            <th scope="col">
              <span className="visually-hidden">{tx("characters.select.tableColMetric")}</span>
            </th>
            {cards.map((c) => (
              <th key={c.id} scope="col">
                <div className="compare-head">
                  <ClassArt art={c.art} size={48} />
                  <div className="compare-name">
                    <span>{c.name}</span>
                    {c.isCurrent && <span className="badge-now">{tx("characters.activeBadge")}</span>}
                  </div>
                </div>
              </th>
            ))}
          </tr>
        </thead>
        <tbody>
          {rows.map((r) => (
            <tr key={r.label}>
              <th scope="row">{r.label}</th>
              {r.cells.map((cell, i) => {
                const pct = r.pct?.[i];
                return (
                  <td key={cards[i].id} className={r.strong ? "strong" : undefined}>
                    {pct === undefined || pct === null ? (
                      cell
                    ) : (
                      <div className="compare-bar">
                        <span>{cell}</span>
                        <div className="bar" role="img" aria-label={`${r.label} ${cell}`}>
                          <span style={{ width: `${pct}%` }} />
                        </div>
                      </div>
                    )}
                  </td>
                );
              })}
            </tr>
          ))}
          <tr>
            <th scope="row">
              <span className="visually-hidden">{tx("characters.select.tableColAction")}</span>
            </th>
            {cards.map((c) => (
              <td key={c.id}>
                {c.isCurrent ? (
                  <button type="button" className="start-now" disabled>
                    {tx("characters.currentlyActive")}
                  </button>
                ) : (
                  <button type="button" className="primary" disabled={busy} onClick={() => onStart(c.id)}>
                    {tx("characters.switchButton")}
                  </button>
                )}
              </td>
            ))}
          </tr>
        </tbody>
      </table>
    </div>
  );
}

/** What makes the preview ask about the PoB file again: its line in the roster, not every roster read. */
function pobStamp(roster: RosterView, id: string): string {
  const pob = roster.characters.find((c) => c.id === id)?.pob;
  return pob ? `${pob.state}:${pob.fileName ?? ""}` : "";
}
