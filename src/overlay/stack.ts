import type { Card } from "../shared/types";

export interface Shown {
  id: number;
  card: Card;
}

/** CSS zoom applies only to the cards. The gaps between them stay in viewport pixels. */
export function cardZoom(available: number, content: number, gaps: number): number {
  if (content <= available || available <= gaps) return 1;
  // Leave room for fractional pixels at the bottom of the stack.
  return Math.max(1, available - gaps - 3) / (content - gaps);
}

function sameDeath(a: Card, b: Card): boolean {
  return a.kind === "repeatedDeath" && b.kind === "repeatedDeath" && a.areaId === b.areaId && a.count === b.count;
}

/**
 * Puts `card` on top of the stack, keeping at most `max`. A death card that comes back with advice
 * takes the place of the same death's card instead. Returns the id of the card it replaced, if any.
 */
export function placeCard(shown: Shown[], id: number, card: Card, max: number): { cards: Shown[]; replaced: number | null } {
  const old = card.kind === "repeatedDeath" && card.advice ? shown.find((s) => sameDeath(s.card, card)) : undefined;
  if (old) return { cards: shown.map((s) => (s === old ? { id, card } : s)), replaced: old.id };
  return { cards: [{ id, card }, ...shown].slice(0, max), replaced: null };
}
