import { useState } from "react";
import {
  fitLabel, fitMark, fitOf, modeLabel, SWAP_LABEL, modItems, modRows, NO_USEFUL_ORB, ODDS_SOURCE, oddsLines, openSlotsText, orbCallLabel,
  pctText, rollText, STRONG_LABEL, timeText, verdictOrbText,
} from "../shared/format";
import type { AppEval, Fit, ItemEval, ItemVerdict, ModReason, ReadMod } from "../shared/types";
import { api } from "../shared/api";
import { statusOf, StatusLine, useEvalModeNow, useItemEvals, type Status } from "./common";
import { HotkeyPanel } from "./HotkeyPanel";
import { SaveToGear } from "./gear/SaveToGear";

type Filter = "all" | "strong" | Fit;

const FILTERS: [Filter, string][] = [
  ["all", "전체"],
  ["strong", STRONG_LABEL],
  ["fit", fitLabel("fit")],
  ["maybe", fitLabel("maybe")],
  ["poor", fitLabel("poor")],
];

const SOURCE_NOTE = `확률은 ${ODDS_SOURCE}로 계산한 추정치예요.`;

function matches(e: ItemEval, filter: Filter): boolean {
  if (filter === "all") return true;
  if (filter === "strong") return Boolean(e.app?.strong);
  return fitOf(e.app, e.verdict) === filter;
}

function ModList({ title, mods }: { title: string; mods: (ModReason | string)[] }) {
  if (mods.length === 0) return null;
  return (
    <>
      <h4>{title}</h4>
      <ul>
        {modItems(mods).map((m, i) => (
          <li key={i}>
            <strong>{m.text}</strong>
            {m.reason && ` — ${m.reason}`}
          </li>
        ))}
      </ul>
    </>
  );
}

function ModTable({ app, mods }: { app: AppEval; mods: ReadMod[] }) {
  return (
    <table>
      <thead>
        <tr>
          <th>옵션</th>
          <th>자리</th>
          <th>등급</th>
          <th>빌드 순위</th>
        </tr>
      </thead>
      <tbody>
        {modRows(app, mods).map((m, i) => (
          <tr key={i} className={m.known ? undefined : "muted"}>
            <td>{m.text}</td>
            <td>{m.side}</td>
            <td>{m.tier}</td>
            <td>{m.rank ?? "—"}</td>
          </tr>
        ))}
      </tbody>
    </table>
  );
}

/** A chance with a bar that fills from empty. */
function Chance({ p }: { p: number | null }) {
  if (p === null) return <>—</>;
  return (
    <>
      {pctText(p)}%
      <span className="bar" aria-hidden="true">
        <span style={{ width: `${Math.min(100, p * 100)}%` }} />
      </span>
    </>
  );
}

/** Every orb the app counted, with the AI's call (detailed) or the quick mode's. */
function OrbTable({ app, verdict }: { app: AppEval; verdict: ItemVerdict | null }) {
  if (app.orbOdds.length === 0) return <p>{NO_USEFUL_ORB}</p>;
  return (
    <table>
      <thead>
        <tr>
          <th>오브</th>
          <th>원하는 옵션</th>
          <th>{app.highTierKo}</th>
          <th>판단</th>
        </tr>
      </thead>
      <tbody>
        {app.orbOdds.map((o) => {
          const call = verdict?.orb_calls?.find((c) => c.orb === o.nameKo);
          const quick = !verdict && app.shortOrb?.orbId === o.orbId ? app.shortOrb : null;
          const apply = call?.apply ?? quick?.apply;
          const notes = [call?.reason, o.loseGood !== null ? oddsLines(o, app.highTierKo)[0] : null].filter(Boolean);
          return (
            <tr key={o.orbId}>
              <td>
                <strong>{o.nameKo}</strong>
                {notes.map((n) => (
                  <span key={n} className="small muted block">
                    {n}
                  </span>
                ))}
              </td>
              <td>
                <Chance p={o.wanted} />
              </td>
              <td>
                <Chance p={o.wanted === null ? null : o.highTier} />
              </td>
              <td className={apply === undefined ? "muted" : apply ? "fit-fit" : "fit-poor"}>
                {apply === undefined ? "—" : orbCallLabel(apply)}
              </td>
            </tr>
          );
        })}
      </tbody>
    </table>
  );
}

function Detail({ e }: { e: ItemEval }) {
  const v = e.verdict;
  const app = e.app;
  const item = e.item;
  const strong = app?.strong;
  return (
    <div className="detail">
      {v?.swap && (
        <div>
          <h4>평가 당시 장비와 비교 · {SWAP_LABEL[v.swap.choice]}</h4>
          <p>{v.swap.reason}</p>
        </div>
      )}
      <p>{v?.summary || app?.lineKo}</p>
      {strong?.kind === "keyItem" && strong.rollPct !== null && <p className="small muted">{rollText(strong.rollPct)}</p>}
      {app && e.mods && (
        <>
          <h4>옵션</h4>
          <ModTable app={app} mods={e.mods} />
        </>
      )}
      {v && (
        <>
          <ModList title="좋은 옵션" mods={v.good_mods} />
          <ModList title="아쉬운 옵션" mods={v.weak_mods} />
        </>
      )}
      <h4>오브</h4>
      {app ? <OrbTable app={app} verdict={v} /> : v && <p>{verdictOrbText(v)}</p>}
      {app?.notesKo.map((n) => (
        <p key={n} className="small muted">
          {n}
        </p>
      ))}
      <h4>아이템</h4>
      <p className="small muted">
        {item.itemClass}
        {item.itemLevel !== null && ` · 아이템 레벨 ${item.itemLevel}`}
        {item.quality !== null && ` · 퀄리티 ${item.quality}%`}
        {item.corrupted && " · 타락"} · {openSlotsText(e.openSlots, item.rarity)}
      </p>
      <ul className="small">
        {item.implicits.map((m) => (
          <li key={`i-${m}`}>{m} (고정)</li>
        ))}
        {!e.mods &&
          item.explicits.map((m, i) => (
            <li key={i}>
              {m.text.split("\n").join(" / ")}
              {m.affix && ` (${m.affix === "prefix" ? "접두어" : "접미어"}${m.tier !== null ? ` ${m.tier}등급` : ""})`}
            </li>
          ))}
      </ul>
      <p className="small muted">
        {e.build ?? "빌드 없음"} · {e.stage} 기준
        {e.model && ` · ${e.model === "app" ? "앱 계산" : e.model}`}
      </p>
      {app && <p className="small muted">{SOURCE_NOTE}</p>}
      <SaveToGear at={e.at} />
    </div>
  );
}

/** One record; its detail is drawn only once opened. A record without an AI answer is a quick one. */
function Row({ e }: { e: ItemEval }) {
  const [open, setOpen] = useState(false);
  const strong = Boolean(e.app?.strong);
  const fit = fitOf(e.app, e.verdict);
  return (
    <details className="panel" onToggle={(ev) => setOpen(ev.currentTarget.open)}>
      <summary>
        <span className="head">{e.item.name ? `${e.item.name} (${e.item.base})` : e.item.base}</span>
        <span className={strong ? "fit strong" : `fit fit-${fit}`}>{strong ? STRONG_LABEL : fitMark(fit)}</span>
        <span className="line">
          {modeLabel(e.verdict !== null)} · {timeText(e.at, true)}
        </span>
      </summary>
      {open && <Detail e={e} />}
    </details>
  );
}

/** Items evaluated with the evaluation key, newest first. */
export function ItemsTab() {
  const evals = useItemEvals();
  const [filter, setFilter] = useState<Filter>("all");
  const modeNow = useEvalModeNow();
  const [busy, setBusy] = useState(false);
  const [message, setMessage] = useState<Status | null>(null);
  const evaluate = async () => {
    setBusy(true);
    setMessage(null);
    const result = await statusOf(api.quickClipboardEval());
    if (result.ok) setFilter("all");
    setMessage(result);
    setBusy(false);
  };

  const shown = evals?.filter((e) => matches(e, filter));
  return (
    <section className="section">
      <h2>아이템 평가</h2>
      <p className="muted small">
        게임에서 아이템에 마우스를 올리고 Ctrl+Alt+C를 누른 뒤 평가 키(기본 F2)를 누르면, 현재 빌드 단계의 기준으로 평가해요.
        {" "}같은 부위의 ‘내 장비’와 자동 비교해요. 열린 카드에서 다른 장비를 복사하고 전환 키(기본 Ctrl+F2)를 누르면 이 카드에서만 비교해요. 다시 누르면 ‘내 장비’로 돌아와요.
        {" "}빠른 평가 카드에서 상세 평가 키(기본 Shift+F2)를 누르면 같은 아이템을 AI로 이어서 평가해요.
      </p>
      {modeNow && (
        <p className="small">
          지금 평가 방식: <strong>{modeLabel(modeNow.detailed)}</strong> ({modeNow.whyKo}) · 설정 탭에서
          바꿀 수 있어요.
        </p>
      )}
      <div className="row">
        <button type="button" disabled={busy} onClick={() => void evaluate()}>
          {busy ? "평가 중…" : "클립보드 빠른 평가"}
        </button>
        <span className="small muted">버튼을 누르면 복사한 아이템을 한 번 읽고 AI 없이 내역에 저장해요.</span>
      </div>
      <StatusLine status={message} />
      <HotkeyPanel />
      {evals?.length === 0 && <p className="muted">아직 평가한 아이템이 없어요.</p>}
      {evals && evals.length > 0 && (
        <div className="stages" role="group" aria-label="필터">
          {FILTERS.map(([f, label]) => (
            <button key={f} type="button" aria-pressed={f === filter} onClick={() => setFilter(f)}>
              {label} {evals.filter((e) => matches(e, f)).length}
            </button>
          ))}
        </div>
      )}
      <div className="list">
        {shown?.map((e) => (
          <Row key={e.evalId ?? e.at} e={e} />
        ))}
      </div>
    </section>
  );
}
