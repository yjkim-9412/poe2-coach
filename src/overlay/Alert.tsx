import { tx } from "../shared/i18n";
import type { ReactNode } from "react";
import { cardTitle, nameOf } from "../shared/format";
import type { Card as CardData } from "../shared/types";
import { Countdown, type Lifetime } from "./Countdown";

/** Cards the coach raised by itself, shown as one line: the player asked for none of them. */
export type AlertCard = Extract<CardData, { kind: "levelUp" | "actChanged" | "repeatedDeath" }>;

/** The AI's advice after repeated deaths is worth a full card; the rest fit in one line. */
export function isAlert(card: CardData): card is AlertCard {
  return card.kind === "levelUp" || card.kind === "actChanged" || (card.kind === "repeatedDeath" && !card.advice);
}

export type MarkShape = "up" | "act" | "warn" | "dot";

export function Mark({ shape, color }: { shape: MarkShape; color: string }) {
  const path = {
    up: <path d="M7 2.5l5 7.5H2z" fill={color} />,
    act: <path d="M3 12.5V2.5h7l-1.5 2.5L10 7.5H3" fill="none" stroke={color} strokeWidth="1.6" strokeLinejoin="round" />,
    warn: <path d="M7 1.8l5.6 10H1.4zM7 5.6v2.9M7 10.2v.2" fill="none" stroke={color} strokeWidth="1.6" strokeLinecap="round" strokeLinejoin="round" />,
    dot: <circle cx="7" cy="7" r="3.5" fill={color} />,
  }[shape];
  return <svg className="alert-mark" width="14" height="14" viewBox="0 0 14 14" aria-hidden="true">{path}</svg>;
}

/** One line: a mark, a short head and the rest, cut off rather than wrapped. */
export function AlertLine({ mark, head, color, children, life, label }: {
  mark: MarkShape; head: string; color: string; children: ReactNode; life?: Lifetime; label: string;
}) {
  return (
    <section className="card alert" aria-label={tx("overlay.alertAria", { label })}>
      <Mark shape={mark} color={color} />
      <strong style={{ color }}>{head}</strong>
      <span className="alert-text">{children}</span>
      {life && <Countdown {...life} />}
    </section>
  );
}

export function Alert({ card, life }: { card: AlertCard; life?: Lifetime }) {
  switch (card.kind) {
    case "levelUp": {
      const [first, ...rest] = card.gems;
      const gems = first ? tx(rest.length ? "overlay.alert.newGemMore" : "overlay.alert.newGem", { name: nameOf(first), more: rest.length }) : null;
      const target = card.nextTarget ? tx("overlay.alert.nextTarget", { name: nameOf(card.nextTarget) }) : null;
      return (
        <AlertLine mark="up" head={tx("overlay.alert.levelUpHead", { level: card.level })} color="var(--accent)" life={life} label={tx("overlay.cardKinds.levelUp")}>
          {[tx("overlay.alert.passivePlusOne"), gems ?? target].filter(Boolean).join(" · ")}
        </AlertLine>
      );
    }
    case "actChanged":
      return (
        <AlertLine mark="act" head={cardTitle(card)} color="#99c6df" life={life} label={tx("overlay.cardKinds.actChanged")}>
          {[card.stageTitle, tx("overlay.alert.checkDefense")].filter(Boolean).join(" · ")}
        </AlertLine>
      );
    case "repeatedDeath":
      return (
        <AlertLine mark="warn" head={tx("overlay.alert.repeatedDeathHead")} color="#f09a8a" life={life} label={tx("overlay.cardKinds.repeatedDeath")}>
          {tx("overlay.alert.repeatedDeathBody", { count: card.count })}
        </AlertLine>
      );
  }
}
