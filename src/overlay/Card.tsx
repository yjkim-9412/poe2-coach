import { cardTitle, nameOf } from "../shared/format";
import type { Card as CardData } from "../shared/types";

const KIND_LABEL: Record<CardData["kind"], string> = {
  levelUp: "레벨업",
  actChanged: "새 막",
  repeatedDeath: "반복 사망",
};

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
      return <p className="card-body">같은 곳에서 계속 쓰러지고 있어요. 장비의 저항과 생명력을 점검해 보세요.</p>;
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
      <p className="card-title">{title}</p>
      <Body card={card} />
    </section>
  );
}
