import { expect, test } from "vitest";
import { actLabel, cardTitle, fitLabel, gemStatus, nameOf, nextGemLevel, openSlotsText, slotLabel, modItems, stageProgressText, targetTaken } from "./format";
import type { ItemVerdict, Marks } from "./types";

const verdict = (fit: ItemVerdict["verdict"]): ItemVerdict => ({
  verdict: fit, good_mods: [], weak_mods: [], orb: "없음", orb_reason: "", summary: "",
});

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

test("item card titles", () => {
  expect(cardTitle({ kind: "itemPending" })).toBe("아이템 평가 중");
  expect(cardTitle({ kind: "itemResult", verdict: verdict("maybe"), openSlots: { prefix: 1, suffix: 0, any: 1 }, reused: false })).toBe(
    "아이템 평가: 애매",
  );
  expect(cardTitle({ kind: "noItem" })).toBe("복사된 아이템이 없어요");
  expect(cardTitle({ kind: "error", messageKo: "앗" })).toBe("코치가 답하지 못했어요");
  expect(fitLabel("fit")).toBe("맞음");
  expect(fitLabel("poor")).toBe("안 맞음");
});

test("open slots say what is free, or how to see it", () => {
  expect(openSlotsText({ prefix: 1, suffix: 0, any: 1 })).toBe("빈 접두어 1 · 빈 접미어 0");
  expect(openSlotsText({ prefix: null, suffix: null, any: null })).toBe("빈 칸: 모름 (Ctrl+Alt+C로 복사하면 보여요)");
});

test("modItems shows weak options, which come as plain text, by their own text", () => {
    expect(modItems(["화염 저항 +10%", "이동 속도 +5%"])).toEqual([
      { text: "화염 저항 +10%", reason: null },
      { text: "이동 속도 +5%", reason: null },
    ]);
    expect(modItems([{ mod_text: "최대 생명력 +80", reason: "빌드 핵심" }])).toEqual([
      { text: "최대 생명력 +80", reason: "빌드 핵심" },
    ]);
});

test("a target is taken when checked by hand or in the pasted tree", () => {
  const marks: Marks = { targets_done: ["a"], gems_done: [], character: { nodes: ["b"], level: 20, unknown: 0 } };
  expect(targetTaken(marks, "a")).toBe(true);
  expect(targetTaken(marks, "b")).toBe(true);
  expect(targetTaken(marks, "c")).toBe(false);
  expect(targetTaken({ ...marks, character: null }, "b")).toBe(false);
});

test("stage progress says the targets, and the path only when the stage has one", () => {
  expect(stageProgressText({ targetsDone: 2, targetsTotal: 3, pathTaken: 0, pathTotal: 0 })).toBe("목표 2/3");
  expect(stageProgressText({ targetsDone: 3, targetsTotal: 3, pathTaken: 30, pathTotal: 48 })).toBe("목표 3/3 · 경로 30/48");
});
