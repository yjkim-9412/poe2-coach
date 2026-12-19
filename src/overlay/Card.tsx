import { cardTitle, nameOf, NO_ORB, openSlotsText } from "../shared/format";
import type { Card as CardData, ModReason } from "../shared/types";

const KIND_LABEL: Record<CardData["kind"], string> = {
  levelUp: "레벨업",
  actChanged: "새 막",
  repeatedDeath: "반복 사망",
  itemPending: "아이템 평가",
  itemResult: "아이템 평가",
  noItem: "아이템 평가",
  error: "알림",
};

const CLOSE_NOTE = "평가 키를 다시 누르면 닫혀요";

function Mods({ label, mods, tone }: { label: string; mods: ModReason[]; tone: "good" | "weak" }) {
  if (mods.length === 0) return null;
  return (
    <div className={`mods ${tone}`}>
      <p className="card-label">{label}</p>
      <ul>
        {mods.map((m) => (
          <li key={m.mod_text}>
            <span className="mod">{m.mod_text}</span> — {m.reason}
          </li>
        ))}
      </ul>
    </div>
  );
}

function CompassIcon() {
  return (
    <svg aria-hidden="true" width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor"
      strokeWidth="2" strokeLinecap="round" strokeLinejoin="round" style={{ color: "var(--accent)" }}>
      <circle cx="12" cy="12" r="9" />
      <path d="M15.5 8.5 L13.5 13.5 L8.5 15.5 L10.5 10.5 Z" />
    </svg>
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
          <p className="card-note">정확한 칸은 게임 Build Planner 표시를 따라 찍으세요</p>
        </>
      );
    }
    case "actChanged":
      return (
        <>
          {card.stageTitle && <p className="card-body">지금 단계: {card.stageTitle}</p>}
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
          <p className="card-note">Claude의 조언이에요</p>
        </>
      ) : (
        <p className="card-body">같은 곳에서 계속 쓰러지고 있어요. 장비의 저항과 생명력을 점검해 보세요.</p>
      );
    case "itemPending":
      return <p className="card-body">Claude가 아이템을 보고 있어요…</p>;
    case "itemResult": {
      const v = card.verdict;
      return (
        <>
          <p className="card-body">{v.summary}</p>
          <Mods label="좋은 옵션" mods={v.good_mods} tone="good" />
          <Mods label="아쉬운 옵션" mods={v.weak_mods} tone="weak" />
          <p className="card-body">
            {v.orb === NO_ORB ? (
              "지금은 쓸 오브가 없어요."
            ) : (
              <>
                추천 오브: <strong>{v.orb}</strong>
                {v.orb_reason && ` — ${v.orb_reason}`}
              </>
            )}
          </p>
          <p className="card-note">
            {openSlotsText(card.openSlots)} · {CLOSE_NOTE}
          </p>
        </>
      );
    }
    case "noItem":
      return <p className="card-body">아이템에 마우스를 올리고 Ctrl+Alt+C를 누른 뒤 평가 키를 누르세요.</p>;
    case "error":
      return <p className="card-body">{card.messageKo}</p>;
  }
}

export function Card({ card }: { card: CardData }) {
  const title = card.kind === "levelUp" ? `${cardTitle(card)} — 패시브 포인트 +1` : cardTitle(card);
  return (
    <section className="card" aria-label={`코치 알림: ${KIND_LABEL[card.kind]}`}>
      <div className="card-head">
        <CompassIcon />
        <span className="who">AI 코치</span>
        <span>· {KIND_LABEL[card.kind]}</span>
        <span className="when">방금</span>
      </div>
      <p className={card.kind === "itemResult" ? `card-title fit-${card.verdict.verdict}` : "card-title"}>{title}</p>
      <Body card={card} />
    </section>
  );
}
