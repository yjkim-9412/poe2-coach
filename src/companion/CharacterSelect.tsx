// The character selection screen (spec 6.7): it covers the whole window, like a game's character select.
// 카드로 고르기 picks a card for the preview only; [이 캐릭터로 시작] switches. 표로 비교 is the same screen's second view.

import { useEffect, useRef, useState } from "react";
import { api, errorText } from "../shared/api";
import { activeCharacters, compareRows, selectView, type CardView } from "../shared/characters";
import { ClassArt } from "../shared/ClassArt";
import { CompassIcon } from "../shared/CompassIcon";
import { agoText } from "../shared/gear";
import type { PobProposal, RosterView } from "../shared/types";
import { StatusLine, type Status } from "./common";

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
  const [view, setView] = useState<View>("cards");
  const [pick, setPick] = useState<string | null>(null);
  const [status, setStatus] = useState<Status | null>(null);
  const [busy, setBusy] = useState(false);
  const root = useRef<HTMLDivElement>(null);
  useEffect(() => root.current?.focus(), []);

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
      aria-label="캐릭터 선택"
      tabIndex={-1}
      ref={root}
      onKeyDown={(e) => e.key === "Escape" && onClose()}
    >
      <div className="select-bar">
        <CompassIcon size={22} color="#E0B05A" />
        <span className="title">POE2 AI 코치</span>
        <div role="group" aria-label="보기" className="seg-group">
          <button type="button" aria-pressed={view === "cards"} onClick={() => setView("cards")}>
            카드로 고르기
          </button>
          <button type="button" aria-pressed={view === "table"} onClick={() => setView("table")}>
            표로 비교
          </button>
        </div>
        <button type="button" className="select-close" onClick={onClose}>
          닫기
        </button>
      </div>

      {view === "cards" ? (
        <div className="select-body">
          <section aria-label="내 캐릭터" className="select-list">
            <h1 className="select-title">캐릭터 선택</h1>
            <p className="muted">고른 캐릭터의 빌드, 로드맵, 장비, 기록으로 바뀌어요.</p>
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
                  {c.isCurrent ? <span className="badge-now">지금 하는 캐릭터</span> : <span>{c.lastLine}</span>}
                </span>
              </button>
            ))}
            <SeenNames roster={roster} busy={busy} onRegister={register} />
            <p className="small dim">
              파티원 이름일 수 있어서 저절로 등록하지 않아요. ·{" "}
              <button type="button" className="link" onClick={onOpenSettings}>
                캐릭터 관리
              </button>
              {archived > 0 && ` · 보관한 캐릭터 ${archived}개`}
            </p>
          </section>

          {select.preview && (
            <Preview
              card={select.preview}
              rosterStamp={roster}
              startLabel={select.startLabel}
              canStart={select.canStart && !busy}
              onStart={() => select.preview && void start(select.preview.id)}
            />
          )}
        </div>
      ) : (
        <main className="select-compare">
          <h1 className="select-title">캐릭터 선택</h1>
          <p className="muted">등록한 캐릭터를 나란히 봐요. 보관한 캐릭터는 표에 넣지 않아요.</p>
          <CompareTable roster={roster} cards={select.cards} busy={busy} onStart={(id) => void start(id)} />
          {archived > 0 && (
            <p className="small muted">
              보관한 캐릭터 {archived}개는 표에서 빠져요. ·{" "}
              <button type="button" className="link" onClick={onOpenSettings}>
                캐릭터 관리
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
      <p className="small muted">로그에서 본 이름 · 내 캐릭터면 등록해요</p>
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
              · {[s.class ?? "직업 미확인", s.level > 0 ? `레벨 ${s.level}` : null, agoText(s.at)].filter(Boolean).join(" · ")}
            </span>
          </span>
          <button type="button" className="accent" disabled={busy} onClick={() => onRegister(s.name)}>
            + 등록
          </button>
        </div>
      ))}
    </div>
  );
}

function Preview({
  card,
  rosterStamp,
  startLabel,
  canStart,
  onStart,
}: {
  card: CardView;
  /** A new roster reads the PoB question again. */
  rosterStamp: RosterView;
  startLabel: string;
  canStart: boolean;
  onStart: () => void;
}) {
  return (
    <section aria-label="고른 캐릭터" className="preview">
      <div className="preview-head">
        <ClassArt art={card.art} size={144} whole />
        <div className="grow">
          <h2 className="preview-name">{card.name}</h2>
          <p className="preview-line">{card.line}</p>
          <p className="small muted">
            {[card.lastLine, card.deaths !== null && `이번 구간 죽음 ${card.deaths}번`].filter(Boolean).join(" · ")}
          </p>
        </div>
      </div>

      <div className="preview-card">
        <span className="small muted">고른 빌드</span>
        <span className="preview-build">{card.build}</span>
        {card.next && <span className="muted">다음 목표: {card.next}</span>}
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

      <PobQuestion key={card.id} id={card.id} stamp={rosterStamp} />

      <div className="preview-start">
        <button type="button" className="primary start" disabled={!canStart} onClick={onStart}>
          {startLabel}
        </button>
        <span className="small muted">게임에서 이 캐릭터로 레벨업하면 저절로 바뀌기도 해요.</span>
      </div>
    </section>
  );
}

/**
 * "이 파일이 맞나요?" (spec 6.6) for the previewed character, when the app found a PoB file it has not asked about.
 * [맞아요] confirms exactly the file shown; either answer reads the question again. Keyed by the character, so an
 * answer or a question never carries over to another card.
 */
function PobQuestion({ id, stamp }: { id: string; stamp: RosterView }) {
  const [proposal, setProposal] = useState<PobProposal | null>(null);
  const [status, setStatus] = useState<Status | null>(null);
  const [busy, setBusy] = useState(false);
  const [reads, setReads] = useState(0);

  useEffect(() => {
    let live = true;
    api.pobProposal(id).then(
      (p) => live && setProposal(p),
      () => live && setProposal(null),
    );
    return () => {
      live = false;
    };
  }, [id, stamp, reads]);

  /** `action` resolves to the line to show, or null when nothing changed (the file dialog was closed). */
  const answer = async (action: Promise<string | null>) => {
    setBusy(true);
    try {
      const text = await action;
      if (text !== null) setStatus({ ok: true, text });
    } catch (e) {
      setStatus({ ok: false, text: errorText(e) });
    } finally {
      setBusy(false);
      setReads((n) => n + 1);
    }
  };

  if (!proposal) return <StatusLine status={status} />;
  const pob = [`PoB ${proposal.className}`, proposal.level !== null && `레벨 ${proposal.level}`].filter(Boolean).join(" · ");
  return (
    <div className="pob-ask" role="group" aria-label="PoB 파일 확인">
      <p className="pob-ask-title">이 파일이 맞나요?</p>
      <p>
        <span className="mono">{proposal.fileName}</span>
        <span className="muted">
          {" "}
          · {pob} · {agoText(proposal.savedAt)} 저장
        </span>
      </p>
      {proposal.similar > 0 && <p className="small muted">비슷한 파일 {proposal.similar}개가 더 있어요.</p>}
      <div className="row">
        <button
          type="button"
          className="accent"
          disabled={busy}
          onClick={() => void answer(api.confirmPobFile(id, proposal.path).then(() => "이 파일을 연결했어요."))}
        >
          맞아요
        </button>
        <button
          type="button"
          disabled={busy}
          onClick={() => void answer(api.choosePobFile(id).then((name) => (name === null ? null : `고른 파일을 연결했어요 · ${name}`)))}
        >
          다른 파일
        </button>
      </div>
      <StatusLine status={status} />
    </div>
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
              <span className="visually-hidden">항목</span>
            </th>
            {cards.map((c) => (
              <th key={c.id} scope="col">
                <div className="compare-head">
                  <ClassArt art={c.art} size={48} />
                  <div className="compare-name">
                    <span>{c.name}</span>
                    {c.isCurrent && <span className="badge-now">지금 하는 캐릭터</span>}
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
                  <td key={cards[i].id} className={r.label === "고른 빌드" ? "strong" : undefined}>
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
              <span className="visually-hidden">바꾸기</span>
            </th>
            {cards.map((c) => (
              <td key={c.id}>
                {c.isCurrent ? (
                  <button type="button" className="start-now" disabled>
                    지금 하는 캐릭터예요
                  </button>
                ) : (
                  <button type="button" className="primary" disabled={busy} onClick={() => onStart(c.id)}>
                    이 캐릭터로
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
