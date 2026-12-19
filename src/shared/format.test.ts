import { expect, test } from "vitest";
import { actLabel, cardTitle, gemStatus, nameOf, nextGemLevel, slotLabel } from "./format";

test("gem status follows level and marks", () => {
  expect(gemStatus(10, 8, false, 10)).toBe("완료"); // past levels count as done
  expect(gemStatus(10, 10, false, 10)).toBe("다음"); // this level
  expect(gemStatus(10, 12, false, 10)).toBe("예정"); // with a gem at this level, later ones wait
  expect(gemStatus(9, 12, false, 12)).toBe("다음"); // otherwise the nearest later level
  expect(gemStatus(5, 12, true, 12)).toBe("완료"); // marked by hand
  expect(gemStatus(70, 12, false, null)).toBe("완료");
});

test("next gem level is the smallest planned level at or above the current one", () => {
  expect(nextGemLevel([1, 8, 12, 31], 10)).toBe(12);
  expect(nextGemLevel([1, 8, 12, 31], 8)).toBe(8);
  expect(nextGemLevel([1, 8], 40)).toBeNull();
});

test("card titles are Korean", () => {
  expect(cardTitle({ kind: "levelUp", level: 12, nextTarget: null, gems: [] })).toBe("레벨 12");
  expect(cardTitle({ kind: "actChanged", act: { act: 2 }, stageTitle: null, tips: [] })).toBe("2막 시작");
  expect(cardTitle({ kind: "actChanged", act: { interlude: 1 }, stageTitle: null, tips: [] })).toBe("막간 1 시작");
  expect(cardTitle({ kind: "actChanged", act: "endgame", stageTitle: null, tips: [] })).toBe("엔드게임 시작");
  expect(cardTitle({ kind: "repeatedDeath", areaId: "G1_4", count: 3 })).toBe("같은 지역에서 3번째 사망");
});

test("labels and names", () => {
  expect(actLabel({ act: 3 })).toBe("3막");
  expect(slotLabel("ring2")).toBe("반지 2");
  expect(nameOf({ nameKo: "신비한 자세", nameEn: "Mystic Stance" })).toBe("신비한 자세");
  expect(nameOf({ nameKo: null, nameEn: "Mystic Stance" })).toBe("Mystic Stance");
});
