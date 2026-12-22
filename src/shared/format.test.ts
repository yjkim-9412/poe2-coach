import { expect, test } from "vitest";
import {
  accountLine, accountState, actLabel, bestOrb, cardTitle, fitLabel, fitOf, gemStatus, itemTone, nameOf, nextGemLevel, oddsLines, openSlotsText,
  pctText, rankOf, reasonText, removalRiskLine, removalRiskUnknown, resetText, shortName, skipNote, slotLabel, modItems, stageProgressText, tierText,
  tightest, usageLevel, verdictOrbText, windowText, withoutRanges, itemMeta,
} from "./format";
import { applyLanguage } from "./i18n";
import type { AccountView, AiPart, AppEval, ItemCard, ItemVerdict, OrbOdds, Skip, UsageWindow } from "./types";

const verdict = (fit: ItemVerdict["verdict"]): ItemVerdict => ({
  verdict: fit, good_mods: [], weak_mods: [], orb: "없음", orb_reason: "", summary: "",
});

test("gem status follows level and marks", () => {
  expect(gemStatus(10, 8, false, 10)).toBe("done"); // past levels count as done
  expect(gemStatus(10, 10, false, 10)).toBe("next"); // this level
  expect(gemStatus(10, 12, false, 10)).toBe("later"); // with a gem at this level, later ones wait
  expect(gemStatus(9, 12, false, 12)).toBe("next"); // otherwise the nearest later level
  expect(gemStatus(5, 12, true, 12)).toBe("done"); // marked by hand
  expect(gemStatus(70, 12, false, null)).toBe("done");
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
  expect(slotLabel("boots")).toBe("장화");
  expect(slotLabel("ring2")).toBe("반지 2");
  expect(nameOf({ nameKo: "신비한 자세", nameEn: "Mystic Stance" })).toBe("신비한 자세");
  expect(nameOf({ nameKo: null, nameEn: "Mystic Stance" })).toBe("Mystic Stance");
});

const app = (fit: AppEval["fit"], strong: AppEval["strong"] = null): AppEval => ({
  strong, fit, keyNumbers: [{ labelKo: "생명력", line: "생명력 최대치 +60", affix: "prefix", tier: 2, bestTier: 1 }],
  lineKo: "", orbOdds: [], highTierKo: "상위 등급(1~2등급)", shortOrb: null, notesKo: [],
});

const itemCard = (a: AppEval, ai: AiPart): { kind: "itemResult" } & ItemCard => ({
  kind: "itemResult",
  item: {
    itemClass: "반지", rarity: "rare", name: null, base: "사파이어 반지", itemLevel: 60, quality: null, corrupted: false,
    implicits: [], explicits: [], advanced: true,
  },
  stageTitle: "1~3막", app: a, mods: [], openSlots: { prefix: 1, suffix: 0, any: 1 }, ai,
});

test("item card titles", () => {
  expect(cardTitle(itemCard(app("fit"), { state: "off" }))).toBe("✓ 쓸 만해요");
  expect(cardTitle(itemCard(app("poor"), { state: "off" }))).toBe("✕ 패스해요");
  expect(cardTitle(itemCard(app("fit"), { state: "waiting" }))).toBe("AI 분석 중…");
  expect(cardTitle(itemCard(app("fit"), { state: "answered", verdict: verdict("maybe"), reused: false }))).toBe("△ 애매함");
  expect(cardTitle(itemCard(app("maybe"), { state: "failed", messageKo: "앗" }))).toBe("△ 애매해요");
  expect(cardTitle(itemCard(app("fit", { kind: "highTier" }), { state: "waiting" }))).toBe("★ 강력 추천");
  expect(cardTitle({ kind: "noItem" })).toBe("복사된 아이템이 없어요");
  expect(cardTitle({ kind: "error", messageKo: "앗" })).toBe("코치가 답하지 못했어요");
  expect(fitLabel("fit")).toBe("맞음");
  expect(fitLabel("poor")).toBe("안 맞음");
});

test("cards and records go by one verdict, colour and orb line", () => {
  expect(fitOf(undefined, null)).toBe("maybe");
  expect(fitOf(app("poor"), verdict("fit"))).toBe("fit");
  expect(itemTone(app("fit", { kind: "highTier" }), null, true)).toBe("strong");
  expect(itemTone(app("fit"), null, true)).toBe("waiting");
  expect(itemTone(app("maybe"), null)).toBe("maybe");
  expect(verdictOrbText(verdict("fit"))).toBe("쓸 만한 오브가 없어요.");
  expect(verdictOrbText({ ...verdict("fit"), orb: "엑잘티드 오브", orb_reason: "빈자리 1" })).toBe("추천 오브: 엑잘티드 오브 — 빈자리 1");
});

test("the quick card's numbers drop the copy's roll ranges; the head line names the base", () => {
  expect(withoutRanges("생명력 최대치 +15(10-19)")).toBe("생명력 최대치 +15");
  expect(withoutRanges("2(1-2)~3(3-4) 물리 가시 피해")).toBe("2~3 물리 가시 피해");
  expect(withoutRanges("1초마다 생명력 2.8(2.1-3) 재생")).toBe("1초마다 생명력 2.8 재생");
  const item = itemCard(app("fit"), { state: "off" }).item;
  expect(itemMeta(item, "1~3막")).toBe("아이템 레벨 60 · 1~3막 기준");
  expect(itemMeta({ ...item, name: "경악의 겉옷", base: "깃털 로브", itemLevel: 5 }, "1~3막")).toBe("깃털 로브 · 아이템 레벨 5 · 1~3막 기준");
});

test("open slots say what is free, or how to see it", () => {
  expect(openSlotsText({ prefix: 1, suffix: 0, any: 1 })).toBe("접두 1자리 · 접미 0자리 남음");
  expect(openSlotsText({ prefix: 0, suffix: 1, any: 1 }, "rare")).toBe("접두 ■■■ 가득 참 · 접미 ■■□ 1자리 남음");
  expect(openSlotsText({ prefix: 1, suffix: 0, any: 1 }, "magic")).toBe("접두 □ 1자리 남음 · 접미 ■ 가득 참");
  expect(openSlotsText({ prefix: null, suffix: null, any: null })).toBe("빈 옵션 자리: 확인 불가 (Ctrl+Alt+C로 다시 복사해 보세요.)");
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

test("stage progress says the targets, and the path only when the stage has one", () => {
  expect(stageProgressText({ targetsDone: 2, targetsTotal: 3, pathTaken: 0, pathTotal: 0 })).toBe("목표 2/3");
  expect(stageProgressText({ targetsDone: 3, targetsTotal: 3, pathTaken: 30, pathTotal: 48 })).toBe("목표 3/3 · 경로 30/48");
});

const now = new Date(2026, 11, 20, 12, 0);
const at = (...parts: [number, number, number, number, number]) => new Date(...parts).getTime() / 1000;
const fiveHour: UsageWindow = { label: "5시간", usedPercent: 23, resetsAt: at(2026, 11, 20, 17, 10) };
const sevenDay: UsageWindow = { label: "7일", usedPercent: 59.6, resetsAt: at(2026, 11, 23, 3, 0) };

test("reset times say the time today, and the date on other days", () => {
  expect(resetText(at(2026, 11, 20, 17, 10), now)).toBe("오후 5:10");
  expect(resetText(at(2026, 11, 20, 9, 5), now)).toBe("오전 9:05");
  expect(resetText(at(2026, 11, 23, 3, 0), now)).toBe("12/23 03:00");
});

test("a usage window says how much is used and when it resets", () => {
  expect(windowText(fiveHour, now)).toBe("5시간 23% 사용 · 오후 5:10 초기화");
  expect(windowText({ ...fiveHour, resetsAt: null }, now)).toBe("5시간 23% 사용");
  expect(tightest([fiveHour, sevenDay])).toEqual(sevenDay);
  expect(tightest([])).toBeNull();
});

test("an account line says the sign-in, or what is left of the tightest limit", () => {
  const view = (status: AccountView["status"], checking = false): AccountView =>
    ({ provider: "claude", label: "Claude Opus 5.5", status, checking, signingIn: false });
  const status = (signIn: "yes" | "no" | "unknown" | "notInstalled", windows: UsageWindow[] = []) =>
    ({ signIn, plan: null, windows, checkedAt: 0 });
  expect(accountLine(view(status("notInstalled")), now)).toBe("설치 안 됨");
  expect(accountLine(view(status("no")), now)).toBe("로그인 필요");
  expect(accountLine(view(status("unknown")), now)).toBe("확인 못 함");
  expect(accountLine(view(null), now)).toBe("확인 못 함");
  expect(accountLine(view(null, true), now)).toBe("확인 중");
  expect(accountLine(view(status("yes", [fiveHour, sevenDay])), now)).toBe("7일 40% 남음 · 12/23 03:00 초기화");
  expect(accountLine(view(status("yes")), now)).toBe("로그인됨");
});

test("reasons read as short Korean", () => {
  expect(reasonText({ kind: "usedUp", window: "5시간", resetsAt: fiveHour.resetsAt }, now)).toBe("5시간 한도 소진(오후 5:10 풀림)");
  expect(reasonText({ kind: "usedUp", window: "5시간", resetsAt: null }, now)).toBe("5시간 한도 소진");
  expect(reasonText({ kind: "signedOut" }, now)).toBe("로그인 필요");
  expect(reasonText({ kind: "notInstalled" }, now)).toBe("설치 안 됨");
  expect(reasonText({ kind: "failed", message: "x" }, now)).toBe("응답 실패");
  expect(shortName("agy")).toBe("agy");
});

test("the note under an answer names the AIs passed over, but not missing ones", () => {
  const skip = (provider: Skip["provider"], reason: Skip["reason"]): Skip => ({ provider, reason });
  const usedUp = skip("claude", { kind: "usedUp", window: "5시간", resetsAt: fiveHour.resetsAt });
  expect(skipNote([usedUp], "codex", now)).toBe("Claude 5시간 한도 소진(오후 5:10 풀림) → Codex가 답했어요");
  expect(skipNote([usedUp, skip("codex", { kind: "failed", message: "x" })], "agy", now)).toBe(
    "Claude 5시간 한도 소진(오후 5:10 풀림) · Codex 응답 실패 → agy가 답했어요",
  );
  expect(skipNote([skip("claude", { kind: "notInstalled" })], "codex", now)).toBeNull();
  expect(skipNote([], "codex", now)).toBeNull();
});

test("orb odds read as the card writes them", () => {
  const odds = (orbId: string, wanted: number | null, loseGood: number | null): OrbOdds => ({
    orbId, nameKo: orbId, wanted, highTier: wanted === null ? null : wanted / 10, ranks: [], loseGood,
  });
  expect(pctText(0.153)).toBe("15");
  expect(pctText(0.004)).toBe("0.4");
  expect(oddsLines(odds("exalted", 0.2, null), "상위 등급(3~4등급)")).toEqual([
    "원하는 옵션이 붙을 확률 20% (추정)",
    "상위 등급(3~4등급)으로 붙을 확률 2% (추정)",
  ]);
  expect(oddsLines({ ...odds("exalted", 0.5, null), highTier: 0.5 }, "상위 등급")).toEqual(["원하는 옵션이 붙을 확률 50% (추정)"]);
  expect(oddsLines(odds("annulment", null, 0.5), "")).toEqual(["좋은 옵션이 제거될 확률 50%"]);
  expect(oddsLines(odds("annulment", null, null), "")).toEqual(["좋은 옵션 제거 위험: 계산 불가"]);
  expect(oddsLines(odds("chaos", 0.2, null), "상위 등급")[0]).toBe("좋은 옵션 제거 위험: 계산 불가");
  expect(removalRiskLine(odds("annulment", null, 0), true)).toBe("좋은 옵션 제거 위험: 계산 불가");
  expect(removalRiskLine(odds("annulment", null, 0))).toBe("좋은 옵션이 제거될 확률 0%");
  expect(removalRiskLine(odds("exalted", null, null))).toBeNull();
  expect(removalRiskUnknown(odds("chaos", 0.2, null))).toBe(true);
  expect(removalRiskUnknown(odds("annulment", null, 0), true)).toBe(true);
  expect(removalRiskUnknown(odds("annulment", null, 0))).toBe(false);
  expect(removalRiskUnknown(odds("exalted", null, null), true)).toBe(false);
  try {
    applyLanguage("en");
    expect(oddsLines(odds("annulment", null, null), "")).toEqual(["Wanted mod removal risk: unknown"]);
  } finally {
    applyLanguage("ko");
  }
  expect(oddsLines(odds("exalted", null, null), "")).toEqual(["남은 자리를 확인할 수 없어 확률을 계산하지 못했어요."]);
  expect(bestOrb([odds("annulment", null, 0.5), odds("exalted", 0.2, null), odds("regal", 0.1, null)])?.orbId).toBe("exalted");
  expect(bestOrb([])).toBeNull();
});

test("modifier rows show their tier against the best and the build rank", () => {
  expect(tierText(2, 1)).toBe("2 / 최고 1");
  expect(tierText(null, 1)).toBe("확인 불가 / 최고 1");
  const mod = { text: "생명력 최대치 +60", affix: "prefix" as const, tier: 2, bestTier: 1, known: true };
  expect(rankOf(app("fit"), mod)).toBe("1순위");
  expect(rankOf(app("fit"), { ...mod, text: "마나 최대치 +20" })).toBeNull();
});

test("an AI's state picks its status icon, and a used-up limit counts until it resets", () => {
  const view = (status: AccountView["status"], checking = false): AccountView =>
    ({ provider: "codex", label: "Codex gpt-6.3-astra", status, checking, signingIn: false });
  const status = (signIn: "yes" | "no" | "unknown" | "notInstalled", windows: UsageWindow[] = []) =>
    ({ signIn, plan: null, windows, checkedAt: 0 });
  const full = (resetsAt: number | null): UsageWindow => ({ label: "주간", usedPercent: 100, resetsAt });
  expect(accountState(view(null, true), now)).toBe("checking");
  expect(accountState(view(null), now)).toBe("unknown");
  expect(accountState(view(status("unknown")), now)).toBe("unknown");
  expect(accountState(view(status("no")), now)).toBe("signIn");
  expect(accountState(view(status("notInstalled")), now)).toBe("missing");
  expect(accountState(view(status("yes", [fiveHour])), now)).toBe("ok");
  expect(accountState(view(status("yes", [full(at(2026, 11, 21, 0, 0))])), now)).toBe("usedUp");
  expect(accountState(view(status("yes", [full(null)])), now)).toBe("usedUp");
  expect(accountState(view(status("yes", [full(at(2026, 11, 20, 9, 0))])), now)).toBe("ok"); // already reset
  expect(accountState(view(status("no"), true), now)).toBe("checking");
});

test("usage bars warn as a limit fills", () => {
  expect(usageLevel(10)).toBe("low");
  expect(usageLevel(69.9)).toBe("low");
  expect(usageLevel(70)).toBe("mid");
  expect(usageLevel(90)).toBe("high");
  expect(usageLevel(100)).toBe("high");
});
