import { expect, test } from "vitest";
import type { Card } from "../shared/types";
import { placeCard, type Shown } from "./stack";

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
