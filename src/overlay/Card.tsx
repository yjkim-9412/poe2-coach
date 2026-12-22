import { tx } from "../shared/i18n";
import { useEffect, useState } from "react";
import {
  answerOf, bestOrb, cardTitle, itemMeta, itemTone, modeLabel, modRows, nameOf, noShortOrb, oddsLines, removalRiskUnknown, openSlotsText, orbCallLabel,
  orbCalls, rollText, sideLabel, tierText, verdictOrbText, withoutRanges,
} from "../shared/format";
import type { AppEval, Card as CardData, ItemCard } from "../shared/types";
import { GearComparison, QuickComparison, ReferenceAction } from "./GearComparison";
import { CompassIcon } from "../shared/CompassIcon";
import { Countdown, type Lifetime } from "./Countdown";

const reusedNote = () => tx("overlay.card.reusedNote");
/** One orb: its name, the call on it ("wait" while the AI decides; none when there is no call), and its odds. */
function OrbRow({ name, apply, lines }: { name: string; apply?: boolean | "wait"; lines: string[] }) {
  return (
    <div className="orb">
      <p className="orb-head">
        <strong>{name}</strong>
        {apply !== undefined && (
          <span className={`orb-call ${apply === "wait" ? "wait" : apply ? "yes" : "no"}`}>
            {apply === "wait" ? tx("verdict.orb.waiting") : orbCallLabel(apply)}
          </span>
        )}
      </p>
      {lines.map((l) => (
        <p key={l} className="card-note">
          {l}
        </p>
      ))}
    </div>
  );
}

/**
 * One orb, to fit the overlay window: the quick mode's, the AI's first recommended one (else its first call), or
 * while it decides the one most likely to add a wanted modifier. The companion's item tab lists them all.
 */
function Orbs({ card }: { card: ItemCard }) {
  const { app, ai } = card;
  if (ai.state === "off") {
    const o = app.shortOrb;
    return o?.apply ? <OrbRow name={o.nameKo} apply lines={[o.lineKo]} /> : <p className="card-note">{noShortOrb()}</p>;
  }
  if (ai.state === "answered") {
    const calls = orbCalls(app, ai.verdict);
    const shown = calls.find((c) => c.call.apply) ?? calls[0];
    if (!shown) return <p className="card-body">{verdictOrbText(ai.verdict)}</p>;
    const { call, odds } = shown;
    const riskUnknown = odds !== null && removalRiskUnknown(odds);
    return (
      <OrbRow name={call.orb} apply={riskUnknown ? undefined : call.apply}
        lines={[riskUnknown ? "" : call.reason, ...(odds ? oddsLines(odds, app.highTierKo) : [])].filter(Boolean)} />
    );
  }
  const best = bestOrb(app.orbOdds);
  return best && <OrbRow name={best.nameKo} apply={ai.state === "waiting" ? "wait" : undefined} lines={oddsLines(best, app.highTierKo)} />;
}

/** The quick mode: the slot's top three wanted modifiers and the item's line for each. */
function KeyNumbers({ app }: { app: AppEval }) {
  return (
    <ul className="key-numbers">
      {app.keyNumbers.map((k) => (
        <li key={k.labelKo}>
          <span className={k.line ? "num" : "num none"}>{k.line ? withoutRanges(k.line) : tx("overlay.card.keyNone")}</span>
          <span className="what">
            {k.labelKo}
            {k.affix && ` · ${sideLabel(k.affix)}`}
            {k.tier !== null && " · " + tx("overlay.card.keyTier", { tier: tierText(k.tier, k.bestTier) })}
          </span>
        </li>
      ))}
    </ul>
  );
}

/** The detailed mode: every modifier with its side, tier and build rank. */
function ModTable({ card }: { card: ItemCard }) {
  if (card.mods.length === 0) return null;
  return (
    <table className="mod-table">
      <thead>
        <tr>
          <th>{tx("items.colMod")}</th>
          <th>{tx("items.colSide")}</th>
          <th>{tx("items.colTier")}</th>
        </tr>
      </thead>
      <tbody>
        {modRows(card.app, card.mods).map((m, i) => (
          <tr key={i} className={m.known ? undefined : "unknown"}>
            <td>
              {m.text}
              {m.rank && <span className="rank">{m.rank}</span>}
            </td>
            <td>{m.side}</td>
            <td>{m.tier}</td>
          </tr>
        ))}
      </tbody>
    </table>
  );
}

function Candidate({ card }: { card: ItemCard }) {
  const { item, app, ai } = card;
  const verdict = answerOf(card);
  const strong = app.strong;
  return (
    <>
      <p className="card-item">
        <strong>{item.name ?? item.base}</strong>
        <span>{itemMeta(item, card.stageTitle)}</span>
      </p>
      <p className="card-body">{verdict?.summary || app.lineKo}</p>
      {card.comparison && <QuickComparison value={card.comparison} />}
      {strong?.kind === "keyItem" && strong.rollPct !== null && <p className="card-note">{rollText(strong.rollPct)}</p>}
      <p className="card-note">{openSlotsText(card.openSlots, item.rarity)}</p>
      {ai.state === "off" ? <KeyNumbers app={app} /> : <ModTable card={card} />}
      <Orbs card={card} />
      {ai.state === "answered" && ai.reused && <p className="card-note">{reusedNote()}</p>}
    </>
  );
}

function ItemBody({ card }: { card: ItemCard }) {
  const { ai, app, comparison } = card;
  return (
    <>
      {comparison?.state === "ready" && ai.state !== "off"
        ? <GearComparison card={card} value={comparison} />
        : <Candidate card={card} />}
      {app.notesKo.map((n) => <p key={n} className="card-note">{n}</p>)}
      {ai.state === "failed" && <p className="card-note">{tx("overlay.card.aiFailedNote", { message: ai.messageKo })}</p>}
      <ReferenceAction card={card} />
      <p className="card-note card-actions">
        {(ai.state === "off" || ai.state === "failed") && (
          <span className="ai-action"><kbd>{card.detailedKey || "Shift+F2"}</kbd> {ai.state === "failed" ? tx("overlay.card.actionRetryAi") : comparison?.state === "ready" ? tx("overlay.card.actionCompareAi") : tx("overlay.card.actionDetailedAi")}</span>
        )}
        {ai.state === "waiting" && <span>{tx("overlay.card.actionWaiting")}</span>}
        {ai.state === "answered" && <span className="ai-action used"><kbd>{card.detailedKey || "Shift+F2"}</kbd> {tx("overlay.card.actionDone")}</span>}
        <span><kbd>{card.evalKey || "F2"}</kbd> {tx("overlay.card.actionClose")}</span>
      </p>
    </>
  );
}

function Body({ card }: { card: CardData }) {
  switch (card.kind) {
    case "levelUp": {
      const label = (name: string, n?: number | null) => n ? tx("overlay.card.gemUncut", { name, level: n }) : name;
      const gems = card.gems.map((g) => {
        const skill = label(nameOf(g), g.uncutLevel);
        const links = g.supports.map((s) => label(s.nameEn, s.uncutLevel));
        return links.length ? tx("overlay.card.gemWithSupports", { skill, supports: links.join(", ") }) : skill;
      });
      return (
        <>
          {card.nextTarget && (
            <p className="card-body">
              {tx("overlay.card.nextTargetLine")}<strong>{nameOf(card.nextTarget)}</strong>
              {card.nextTarget.noteKo && ` — ${card.nextTarget.noteKo}`}
            </p>
          )}
          {gems.length > 0 && <p className="card-body">{tx("overlay.card.newGemsLine", { gems: gems.join(", ") })}</p>}
          <p className="card-note">{tx("overlay.card.buildPlannerHint")}</p>
        </>
      );
    }
    case "actChanged":
      return (
        <>
          {card.stageTitle && <p className="card-body">{tx("overlay.card.currentStage", { stage: card.stageTitle })}</p>}
          {card.tips.map((t) => (
            <p key={t} className="card-body">
              {t}
            </p>
          ))}
          <p className="card-note">{tx("overlay.card.actCheckDefense")}</p>
        </>
      );
    case "repeatedDeath":
      return card.advice ? (
        <>
          <p className="card-body">{card.advice}</p>
          <p className="card-note">{tx("overlay.card.aiAdviceNote")}</p>
        </>
      ) : (
        <p className="card-body">{tx("overlay.card.deathDefaultBody")}</p>
      );
    case "itemResult":
      return <ItemBody card={card} />;
    case "noItem":
      return <p className="card-body">{tx("overlay.card.noItemBody")}</p>;
    case "error":
      return <p className="card-body">{card.messageKo}</p>;
  }
}

/** Mounted only for a pending request. Elapsed time is independent of animation cycles
 * and catches up after WebView2 throttles timers while the overlay is hidden. */
function AnalysisIndicator({ strongLabel }: { strongLabel?: string }) {
  const [seconds, setSeconds] = useState(0);
  useEffect(() => {
    const start = performance.now();
    const timer = window.setInterval(() => setSeconds(Math.floor((performance.now() - start) / 1000)), 1000);
    return () => window.clearInterval(timer);
  }, []);

  return (
    <div className="card-title analysis-indicator" role="status">
      <span className="analysis-mark" aria-hidden="true" />
      {tx("overlay.card.analyzingTitle")}
      {strongLabel && <span className="analysis-strong">{strongLabel}</span>}
      <span className="analysis-track" aria-hidden="true" />
      <span className="analysis-time" role="timer" aria-live="off">{tx("time.seconds", { seconds })}</span>
    </div>
  );
}

type Tone = "strong" | "fit" | "maybe" | "poor";

/** A finished item verdict: the app's, or the AI's once it answered. None while the AI is asked. Its title already
 *  starts with a mark (✓ · ✕ · ★); the card adds a rail and a pill so it reads without telling green from red. */
function toneOf(card: CardData): Tone | null {
  if (card.kind !== "itemResult" || card.ai.state === "waiting") return null;
  return itemTone(card.app, answerOf(card)) as Tone;
}

export function Card({ card, life }: { card: CardData; life?: Lifetime }) {
  const title = card.kind === "levelUp" ? tx("overlay.cardTitle.levelUpFull", { level: card.level }) : cardTitle(card);
  const comparing = card.kind === "itemResult" && card.comparison?.state === "ready" && card.ai.state !== "off";
  const kind = comparing ? tx("overlay.cardKinds.gearComparison") : card.kind === "itemResult" ? `${tx("overlay.cardKinds.itemResult")} · ${modeLabel(card.ai.state !== "off")}` : tx(`overlay.cardKinds.${card.kind}`);
  const analyzing = card.kind === "itemResult" && card.ai.state === "waiting";
  const tone = toneOf(card);
  const titleClass = tone === null ? "card-title" : `card-title verdict ${tone === "strong" ? "strong" : `fit-${tone}`}`;
  return (
    <section className={tone ? `card tone-${tone}` : "card"} aria-label={tx("overlay.alertAria", { label: kind })}>
      <div className="card-head">
        <CompassIcon size={16} color="var(--accent)" />
        <span className="who">{tx("app.coachName")}</span>
        <span>· {kind}</span>
        {!analyzing && <span className="when">{comparing ? card.stageTitle : tx("overlay.justNow")}</span>}
      </div>
      {analyzing
        ? <AnalysisIndicator strongLabel={card.app.strong ? title : undefined} />
        : !comparing && <p className={titleClass}>{title}</p>}
      <Body card={card} />
      {life && <Countdown {...life} />}
    </section>
  );
}
