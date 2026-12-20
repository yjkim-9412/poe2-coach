import { useEffect, useState } from "react";
import {
  answerOf, bestOrb, cardTitle, itemMeta, itemTone, modeLabel, modRows, nameOf, NO_SHORT_ORB, oddsLines, openSlotsText, orbCallLabel,
  orbCalls, rollText, sideLabel, tierText, verdictOrbText, withoutRanges,
} from "../shared/format";
import type { AppEval, Card as CardData, ItemCard } from "../shared/types";
import { GearComparison, QuickComparison, ReferenceAction } from "./GearComparison";
import { CompassIcon } from "../shared/CompassIcon";

const KIND_LABEL: Record<CardData["kind"], string> = {
  levelUp: "레벨업",
  actChanged: "새 막",
  repeatedDeath: "반복 사망",
  itemResult: "아이템 평가",
  noItem: "아이템 평가",
  error: "알림",
};

const REUSED_NOTE = "같은 아이템의 이전 평가 결과예요. AI를 다시 호출하지 않았어요.";
/** One orb: its name, the call on it ("wait" while the AI decides; none when there is no call), and its odds. */
function OrbRow({ name, apply, lines }: { name: string; apply?: boolean | "wait"; lines: string[] }) {
  return (
    <div className="orb">
      <p className="orb-head">
        <strong>{name}</strong>
        {apply !== undefined && (
          <span className={`orb-call ${apply === "wait" ? "wait" : apply ? "yes" : "no"}`}>
            {apply === "wait" ? "판단 중" : orbCallLabel(apply)}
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
    return o?.apply ? <OrbRow name={o.nameKo} apply lines={[o.lineKo]} /> : <p className="card-note">{NO_SHORT_ORB}</p>;
  }
  if (ai.state === "answered") {
    const calls = orbCalls(app, ai.verdict);
    const shown = calls.find((c) => c.call.apply) ?? calls[0];
    if (!shown) return <p className="card-body">{verdictOrbText(ai.verdict)}</p>;
    const { call, odds } = shown;
    return (
      <OrbRow name={call.orb} apply={call.apply}
        lines={[call.reason, ...(odds ? oddsLines(odds, app.highTierKo) : [])].filter(Boolean)} />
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
          <span className={k.line ? "num" : "num none"}>{k.line ? withoutRanges(k.line) : "없음"}</span>
          <span className="what">
            {k.labelKo}
            {k.affix && ` · ${sideLabel(k.affix)}`}
            {k.tier !== null && ` · 등급 ${tierText(k.tier, k.bestTier)}`}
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
          <th>옵션</th>
          <th>자리</th>
          <th>등급</th>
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
      {ai.state === "answered" && ai.reused && <p className="card-note">{REUSED_NOTE}</p>}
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
      {ai.state === "failed" && <p className="card-note">{ai.messageKo} 앱이 계산한 결과만 표시했어요.</p>}
      <ReferenceAction card={card} />
      <p className="card-note card-actions">
        {(ai.state === "off" || ai.state === "failed") && (
          <span className="ai-action"><kbd>{card.detailedKey || "Shift+F2"}</kbd> {ai.state === "failed" ? "AI 재시도" : comparison?.state === "ready" ? "AI 교체 비교" : "AI 상세 평가"}</span>
        )}
        {ai.state === "waiting" && <span>AI 답변 대기 중</span>}
        <span><kbd>{card.evalKey || "F2"}</kbd> 닫기</span>
      </p>
    </>
  );
}

function Body({ card }: { card: CardData }) {
  switch (card.kind) {
    case "levelUp": {
      const label = (name: string, n?: number | null) => n ? `${name} 젬 Lv.${n}+` : name;
      const gems = card.gems.map((g) => {
        const skill = label(nameOf(g), g.uncutLevel);
        const links = g.supports.map((s) => label(s.nameEn, s.uncutLevel));
        return links.length ? `${skill} (보조 ${links.join(", ")})` : skill;
      });
      return (
        <>
          {card.nextTarget && (
            <p className="card-body">
              다음 목표: <strong>{nameOf(card.nextTarget)}</strong>
              {card.nextTarget.noteKo && ` — ${card.nextTarget.noteKo}`}
            </p>
          )}
          {gems.length > 0 && <p className="card-body">새 젬: {gems.join(", ")}</p>}
          <p className="card-note">정확한 위치는 게임 내 Build Planner 표시를 보고 찍어 주세요</p>
        </>
      );
    }
    case "actChanged":
      return (
        <>
          {card.stageTitle && <p className="card-body">현재 단계: {card.stageTitle}</p>}
          {card.tips.map((t) => (
            <p key={t} className="card-body">
              {t}
            </p>
          ))}
          <p className="card-note">저항과 생명력을 점검할 때예요</p>
        </>
      );
    case "repeatedDeath":
      return card.advice ? (
        <>
          <p className="card-body">{card.advice}</p>
          <p className="card-note">AI 코치의 조언이에요</p>
        </>
      ) : (
        <p className="card-body">같은 곳에서 계속 쓰러지고 있어요. 장비의 저항과 생명력을 점검해 보세요.</p>
      );
    case "itemResult":
      return <ItemBody card={card} />;
    case "noItem":
      return <p className="card-body">아이템에 마우스를 올리고 Ctrl+Alt+C를 누른 뒤 평가 키를 눌러 주세요.</p>;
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
      AI 분석 중
      {strongLabel && <span className="analysis-strong">{strongLabel}</span>}
      <span className="analysis-track" aria-hidden="true" />
      <span className="analysis-time" role="timer" aria-live="off">{seconds}초</span>
    </div>
  );
}

/** The title's colour for a local verdict or a finished AI response. */
function titleClass(card: CardData): string {
  if (card.kind !== "itemResult") return "card-title";
  const tone = itemTone(card.app, answerOf(card));
  return tone === "strong" ? "card-title strong" : `card-title fit-${tone}`;
}

export function Card({ card }: { card: CardData }) {
  const title = card.kind === "levelUp" ? `${cardTitle(card)} — 패시브 포인트 +1` : cardTitle(card);
  const comparing = card.kind === "itemResult" && card.comparison?.state === "ready" && card.ai.state !== "off";
  const kind = comparing ? "장비 비교" : card.kind === "itemResult" ? `${KIND_LABEL.itemResult} · ${modeLabel(card.ai.state !== "off")}` : KIND_LABEL[card.kind];
  const analyzing = card.kind === "itemResult" && card.ai.state === "waiting";
  return (
    <section className="card" aria-label={`코치 알림: ${kind}`}>
      <div className="card-head">
        <CompassIcon size={16} color="var(--accent)" />
        <span className="who">AI 코치</span>
        <span>· {kind}</span>
        {!analyzing && <span className="when">{comparing ? card.stageTitle : "방금"}</span>}
      </div>
      {analyzing
        ? <AnalysisIndicator strongLabel={card.app.strong ? title : undefined} />
        : !comparing && <p className={titleClass(card)}>{title}</p>}
      <Body card={card} />
    </section>
  );
}
