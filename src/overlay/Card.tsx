import {
  answerOf, bestOrb, cardTitle, itemMeta, itemTone, modeLabel, modRows, nameOf, NO_SHORT_ORB, oddsLines, openSlotsText, orbCallLabel,
  orbCalls, rollText, sideLabel, tierText, verdictOrbText, withoutRanges,
} from "../shared/format";
import type { AppEval, Card as CardData, ItemCard } from "../shared/types";
import { CompassIcon } from "../shared/CompassIcon";

const KIND_LABEL: Record<CardData["kind"], string> = {
  levelUp: "레벨업",
  actChanged: "새 막",
  repeatedDeath: "반복 사망",
  itemResult: "아이템 평가",
  noItem: "아이템 평가",
  error: "알림",
};

const CLOSE_NOTE = "평가 키를 다시 누르면 닫혀요";
const REUSED_NOTE = "같은 아이템의 이전 평가 결과예요. AI를 다시 호출하지 않았어요.";
const QUICK_NOTE = "AI 호출 없이 바로 평가했어요.";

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

function ItemBody({ card }: { card: ItemCard }) {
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
      {strong?.kind === "keyItem" && strong.rollPct !== null && <p className="card-note">{rollText(strong.rollPct)}</p>}
      <p className="card-note">{openSlotsText(card.openSlots, item.rarity)}</p>
      {ai.state === "off" ? <KeyNumbers app={app} /> : <ModTable card={card} />}
      <Orbs card={card} />
      {app.notesKo.map((n) => (
        <p key={n} className="card-note">
          {n}
        </p>
      ))}
      {ai.state === "failed" && <p className="card-note">{ai.messageKo} 앱이 계산한 결과만 표시했어요.</p>}
      {ai.state === "answered" && ai.reused && <p className="card-note">{REUSED_NOTE}</p>}
      <p className="card-note">
        {ai.state === "off" && `${QUICK_NOTE} · `}
        {CLOSE_NOTE}
      </p>
    </>
  );
}

function Body({ card }: { card: CardData }) {
  switch (card.kind) {
    case "levelUp": {
      const gems = card.gems.map((g) =>
        g.supports.length ? `${nameOf(g)} (보조: ${g.supports.map((s) => s.nameEn).join(", ")})` : nameOf(g),
      );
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

/** The title's colour: a strong pick, the verdict, or waiting for the AI. */
function titleClass(card: CardData): string {
  if (card.kind !== "itemResult") return "card-title";
  const tone = itemTone(card.app, answerOf(card), card.ai.state === "waiting");
  return tone === "strong" || tone === "waiting" ? `card-title ${tone}` : `card-title fit-${tone}`;
}

export function Card({ card }: { card: CardData }) {
  const title = card.kind === "levelUp" ? `${cardTitle(card)} — 패시브 포인트 +1` : cardTitle(card);
  const kind = card.kind === "itemResult" ? `${KIND_LABEL.itemResult} · ${modeLabel(card.ai.state !== "off")}` : KIND_LABEL[card.kind];
  return (
    <section className="card" aria-label={`코치 알림: ${kind}`}>
      <div className="card-head">
        <CompassIcon size={16} color="var(--accent)" />
        <span className="who">AI 코치</span>
        <span>· {kind}</span>
        <span className="when">방금</span>
      </div>
      <p className={titleClass(card)}>{title}</p>
      <Body card={card} />
    </section>
  );
}
