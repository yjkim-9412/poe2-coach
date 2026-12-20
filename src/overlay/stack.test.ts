import { expect, test } from "vitest";
import type { Card } from "../shared/types";
import { cardZoom, placeCard, type Shown } from "./stack";

test("a stack that fits keeps its font size", () => {
  expect(cardZoom(520, 520, 10)).toBe(1);
  expect(cardZoom(960, 703, 20)).toBe(1);
});

test("the item and progress cards fit a short window including unscaled gaps", () => {
  for (const [content, gaps] of [[703, 12], [850, 18], [525, 0], [524.859375, 18], [520.28125, 12]]) {
    const zoom = cardZoom(520, content, gaps);
    expect((content - gaps) * zoom + gaps).toBeLessThanOrEqual(517.01);
    expect(zoom).toBeGreaterThan(0);
  }
});

const level = (n: number): Card => ({ kind: "levelUp", level: n, nextTarget: null, gems: [] });
const death = (count: number, advice?: string): Card => ({ kind: "repeatedDeath", areaId: "G2_3", count, advice });

test("new cards go on top and the oldest falls off", () => {
  let shown: Shown[] = [];
  for (const id of [1, 2, 3]) shown = placeCard(shown, id, level(id), 2).cards;
  expect(shown.map((s) => s.id)).toEqual([3, 2]);
});

test("advice replaces its death card where it is", () => {
  const shown: Shown[] = [{ id: 2, card: level(5) }, { id: 1, card: death(3) }];
  const { cards, replaced } = placeCard(shown, 3, death(3, "저항을 맞추세요."), 2);
  expect(replaced).toBe(1);
  expect(cards.map((s) => s.id)).toEqual([2, 3]);
  expect(cards[1].card).toEqual(death(3, "저항을 맞추세요."));
});

test("advice for a card already gone, or another death, comes as a new card", () => {
  const shown: Shown[] = [{ id: 1, card: death(3) }];
  const { cards, replaced } = placeCard(shown, 2, death(4, "다른 조언"), 2);
  expect(replaced).toBeNull();
  expect(cards.map((s) => s.id)).toEqual([2, 1]);
});
