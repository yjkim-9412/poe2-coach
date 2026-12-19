import type { ActKey, Card, SlotKind } from "./types";

/** How long an event card stays on the overlay. */
export const CARD_SECONDS = 8;

/**
 * Whether the game must restart before a written `.build` shows in Build Planner (spec 4.3 #1).
 * Unknown until the game check (docs/game-checks.md); set to true if the check says so.
 */
export const BUILD_NEEDS_RESTART = false;

export type GemStatus = "완료" | "다음" | "예정";

/**
 * `nextLevel`: the smallest planned gem level at or above `level` (see `nextGemLevel`).
 * Gems from earlier levels count as done; the ones at `nextLevel` are next.
 */
export function gemStatus(level: number, fromLevel: number, done: boolean, nextLevel: number | null): GemStatus {
  if (done || fromLevel < level) return "완료";
  return fromLevel === nextLevel ? "다음" : "예정";
}

export function nextGemLevel(planned: number[], level: number): number | null {
  const later = planned.filter((l) => l >= level);
  return later.length ? Math.min(...later) : null;
}

export function actLabel(act: ActKey): string {
  if (act === "endgame") return "엔드게임";
  return "act" in act ? `${act.act}막` : `막간 ${act.interlude}`;
}

export function cardTitle(card: Card): string {
  switch (card.kind) {
    case "levelUp":
      return `레벨 ${card.level}`;
    case "actChanged":
      return `${actLabel(card.act)} 시작`;
    case "repeatedDeath":
      return `같은 지역에서 ${card.count}번째 사망`;
  }
}

const SLOT_LABELS: Record<SlotKind, string> = {
  weapon: "무기",
  offhand: "보조 무기",
  helmet: "투구",
  body: "갑옷",
  gloves: "장갑",
  boots: "신발",
  belt: "허리띠",
  amulet: "목걸이",
  ring1: "반지 1",
  ring2: "반지 2",
};

export function slotLabel(slot: SlotKind): string {
  return SLOT_LABELS[slot];
}

/** The plan's Korean name when it has one, else the English name. */
export function nameOf(x: { nameKo: string | null; nameEn: string }): string {
  return x.nameKo ?? x.nameEn;
}

/** Today's date in local time as `YYYY-MM-DD`, as the history files are named. */
export function todayKey(now = new Date()): string {
  const pad = (n: number) => String(n).padStart(2, "0");
  return `${now.getFullYear()}-${pad(now.getMonth() + 1)}-${pad(now.getDate())}`;
}
