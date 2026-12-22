import { tx } from "../shared/i18n";
import { useState } from "react";
import {
  fitLabel, fitMark, fitOf, modeLabel, swapLabel, modItems, modRows, noUsefulOrb, oddsSource, removalRiskLine, removalRiskUnknown, openSlotsText, orbCallLabel,
  pctText, rollText, strongLabel, timeText, verdictOrbText,
} from "../shared/format";
import type { AppEval, Fit, ItemEval, ItemVerdict, ModReason, ReadMod } from "../shared/types";
import { api } from "../shared/api";
import { statusOf, StatusLine, useEvalModeNow, useItemEvals, type Status } from "./common";
import { HotkeyPanel } from "./HotkeyPanel";
import { SaveToGear } from "./gear/SaveToGear";

type Filter = "all" | "strong" | Fit;

const filterOptions = (): [Filter, string][] => [
  ["all", tx("items.filterAll")],
  ["strong", strongLabel()],
  ["fit", fitLabel("fit")],
  ["maybe", fitLabel("maybe")],
  ["poor", fitLabel("poor")],
];

const sourceNote = () => tx("common.oddsSourceNote", { source: oddsSource() });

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
          <th>{tx("items.colMod")}</th>
          <th>{tx("items.colSide")}</th>
          <th>{tx("items.colTier")}</th>
          <th>{tx("items.colRank")}</th>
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
function OrbTable({ app, verdict, incomplete }: { app: AppEval; verdict: ItemVerdict | null; incomplete: boolean }) {
  if (app.orbOdds.length === 0) return <p>{noUsefulOrb()}</p>;
  return (
    <table>
      <thead>
        <tr>
          <th>{tx("items.colOrb")}</th>
          <th>{tx("items.colWanted")}</th>
          <th>{app.highTierKo}</th>
          <th>{tx("items.colCall")}</th>
        </tr>
      </thead>
      <tbody>
        {app.orbOdds.map((o) => {
          const call = verdict?.orb_calls?.find((c) => c.orb === o.nameKo);
          const quick = !verdict && app.shortOrb?.orbId === o.orbId ? app.shortOrb : null;
          const riskUnknown = removalRiskUnknown(o, incomplete);
          // Old cached AI advice may quote the previous, misleading percentage.
          const apply = riskUnknown ? undefined : call?.apply ?? quick?.apply;
          const notes = [riskUnknown ? null : call?.reason, removalRiskLine(o, incomplete)].filter(Boolean);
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
          <h4>{tx("items.comparisonHeading", { choice: swapLabel(v.swap.choice) })}</h4>
          <p>{v.swap.reason}</p>
        </div>
      )}
      <p>{v?.summary || app?.lineKo}</p>
      {strong?.kind === "keyItem" && strong.rollPct !== null && <p className="small muted">{rollText(strong.rollPct)}</p>}
      {app && e.mods && (
        <>
          <h4>{tx("items.sectionMods")}</h4>
          <ModTable app={app} mods={e.mods} />
        </>
      )}
      {v && (
        <>
          <ModList title={tx("items.sectionGoodMods")} mods={v.good_mods} />
          <ModList title={tx("items.sectionWeakMods")} mods={v.weak_mods} />
        </>
      )}
      <h4>{tx("items.sectionOrbs")}</h4>
      {app ? <OrbTable app={app} verdict={v} incomplete={!e.mods?.length || e.mods.some((m) => !m.known) || e.openSlots.any == null} /> : v && <p>{verdictOrbText(v)}</p>}
      {app?.notesKo.map((n) => (
        <p key={n} className="small muted">
          {n}
        </p>
      ))}
      <h4>{tx("items.sectionItem")}</h4>
      <p className="small muted">
        {item.itemClass}
        {item.itemLevel !== null && " · " + tx("items.metaItemLevel", { level: item.itemLevel })}
        {item.quality !== null && " · " + tx("items.metaQuality", { quality: item.quality })}
        {item.corrupted && " · " + tx("items.metaCorrupted")} · {openSlotsText(e.openSlots, item.rarity)}
      </p>
      <ul className="small">
        {item.implicits.map((m) => (
          <li key={`i-${m}`}>{tx("items.implicitTag", { mod: m })}</li>
        ))}
        {!e.mods &&
          item.explicits.map((m, i) => (
            <li key={i}>
              {m.text.split("\n").join(" / ")}
              {m.affix && tx("items.explicitAffixTag", { affix: tx(`affix.${m.affix}`), tier: m.tier !== null ? " " + tx("affix.tierLabel", { tier: m.tier }) : "" })}
            </li>
          ))}
      </ul>
      <p className="small muted">
        {e.build ?? tx("items.noBuild")} · {tx("items.stageBasis", { stage: e.stage })}
        {e.model && ` · ${e.model === "app" ? tx("items.modelApp") : e.model}`}
      </p>
      {app && <p className="small muted">{sourceNote()}</p>}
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
        <span className={strong ? "fit strong" : `fit fit-${fit}`}>{strong ? strongLabel() : fitMark(fit)}</span>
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
      <h2>{tx("items.heading")}</h2>
      <p className="muted small">
        {tx("items.instructions")}

      </p>
      {modeNow && (
        <p className="small">
          {tx("items.currentMode", { mode: modeLabel(modeNow.detailed), why: modeNow.whyKo })}

        </p>
      )}
      <div className="row">
        <button type="button" disabled={busy} onClick={() => void evaluate()}>
          {busy ? tx("items.quickEvalBusy") : tx("items.quickEvalButton")}
        </button>
        <span className="small muted">{tx("items.quickEvalHint")}</span>
      </div>
      <StatusLine status={message} />
      <HotkeyPanel />
      {evals?.length === 0 && <p className="muted">{tx("items.empty")}</p>}
      {evals && evals.length > 0 && (
        <div className="stages" role="group" aria-label={tx("items.filterAriaLabel")}>
          {filterOptions().map(([f, label]) => (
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
