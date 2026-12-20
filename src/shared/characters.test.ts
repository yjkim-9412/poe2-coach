import { afterEach, beforeEach, describe, expect, test } from "vitest";
import { applyLanguage, tx } from "./i18n";
import {
  classLevel, compareRows, josaReul, withReul, josaRo, nameParams, newestOnly, pobCell, selectView, shouldShowStartLine, startLine, switchLine, undoLabel,
} from "./characters";
import type { CharacterCard, RosterView } from "./types";

const NOW = Date.UTC(2026, 11, 20, 12, 0, 0);
const SEC = NOW / 1000;

const card = (id: string, over: Partial<CharacterCard> = {}): CharacterCard => ({
  id,
  name: null,
  class: null,
  art: null,
  level: 0,
  act: null,
  buildTitle: null,
  nextTarget: null,
  lastPlayed: null,
  archived: false,
  roadmap: null,
  gems: null,
  gearFit: null,
  deathsThisStage: null,
  gearMethod: "code",
  buildFile: null,
  pob: { state: "none", fileName: null, textKo: "PoB 파일 없음 · 빌드 코드로 동기화", treeKo: null },
  ...over,
});

const monk = card("c1", {
  name: "번개몽크", class: "몽크", art: { class: "Monk", index: 3 }, level: 45, act: { act: 3 },
  buildTitle: "몽크 번개 레벨링", nextTarget: "빠른 발놀림", lastPlayed: SEC - 60,
  roadmap: [38, 112], gems: [9, 14], gearFit: [7, 10], deathsThisStage: 2, gearMethod: "file",
});
const warrior = card("c2", {
  name: "얼음워리어", class: "워리어", art: { class: "Warrior", index: 0 }, level: 22, act: { act: 2 },
  buildTitle: "얼음 창 워리어", nextTarget: "서리 손길", lastPlayed: SEC - 90000,
  roadmap: [19, 104], gems: [5, 11], gearFit: [4, 10], deathsThisStage: 0,
});
const old = card("c3", { name: "TestChar", class: "Ranger", level: 88, archived: true, lastPlayed: SEC - 40 * 86400 });

const roster = (current: string | null, characters = [monk, warrior, old]): RosterView => ({
  current, autoSwitch: true, toastOnSwitch: true, characters, seen: [], hiddenCount: 0,
});

describe("selectView", () => {
  test("selectView keeps the picked card when current changes underneath", () => {
    // The player picked 얼음워리어; a log line then switches the app to another character and the screen re-reads.
    const before = selectView(roster("c1"), "c2", NOW);
    expect(before.preview?.id).toBe("c2");
    const third = card("c4", { name: "TestChar", level: 10 });
    const after = selectView(roster("c4", [monk, warrior, third]), "c2", NOW);
    expect(after.preview?.id).toBe("c2");
    expect(after.canStart).toBe(true);
    expect(after.cards.find((c) => c.id === "c4")?.isCurrent).toBe(true);
    // The pick became the current character underneath: still shown, now not startable.
    const same = selectView(roster("c2"), "c2", NOW);
    expect(same.preview?.id).toBe("c2");
    expect(same.canStart).toBe(false);
  });

  test("selectView falls back to the current character when the pick is gone", () => {
    expect(selectView(roster("c1"), null, NOW).preview?.id).toBe("c1");
    expect(selectView(roster("c1"), "c9", NOW).preview?.id).toBe("c1");
    // An archived character is not on the screen, so it cannot stay picked.
    expect(selectView(roster("c1"), "c3", NOW).preview?.id).toBe("c1");
    expect(selectView(roster(null, []), null, NOW).preview).toBeNull();
  });

  test("selectView disables start for the current character", () => {
    const cur = selectView(roster("c1"), "c1", NOW);
    expect(cur.startLabel).toBe("지금 하는 캐릭터예요");
    expect(cur.canStart).toBe(false);
    const other = selectView(roster("c1"), "c2", NOW);
    expect(other.startLabel).toBe("이 캐릭터로 시작");
    expect(other.canStart).toBe(true);
  });

  test("selectView changes only the preview when a card is picked", () => {
    const r = roster("c1");
    const first = selectView(r, null, NOW);
    const picked = selectView(r, "c2", NOW);
    expect(picked.cards).toEqual(first.cards);
    expect(picked.cards.map((c) => c.id)).toEqual(["c1", "c2"]);
    expect(picked.cards.filter((c) => c.isCurrent).map((c) => c.id)).toEqual(["c1"]);
    expect(first.preview?.id).toBe("c1");
    expect(picked.preview?.id).toBe("c2");
    expect(r.current).toBe("c1");
  });

  test("selectView cards read as the canvas writes them", () => {
    const [m, w] = selectView(roster("c1"), "c2", NOW).cards;
    expect(m).toMatchObject({ name: "번개몽크", line: "몽크 · 레벨 45 · 3막", build: "몽크 번개 레벨링", lastLine: "지금 하는 캐릭터" });
    expect(w.lastLine).toBe("마지막 플레이 어제");
    expect(w.bars).toEqual([
      { label: "패시브 로드맵", text: "19 / 104개 찍음", pct: 18, aria: "패시브 로드맵 104개 중 19개" },
      { label: "스킬 젬", text: "5 / 11개 갖춤", pct: 45, aria: "스킬 젬 11개 중 5개" },
      { label: "빌드에 맞는 장비", text: "4 / 10칸", pct: 40, aria: "빌드에 맞는 장비 10칸 중 4칸" },
    ]);
    const unknown = selectView(roster("c5", [card("c5")]), null, NOW).cards[0];
    expect(unknown).toMatchObject({ name: "이름 모르는 캐릭터", line: "직업 미확인 · 레벨 미확인", build: "고른 빌드 없음" });
    expect(unknown.bars.map((b) => b.text)).toEqual(["—", "—", "—"]);
  });
});

test("compareRows leaves out archived characters and follows the spec's row order", () => {
  const rows = compareRows(roster("c1"), NOW);
  expect(rows.map((r) => r.label)).toEqual([
    "직업·레벨", "진행 중인 막", "고른 빌드",
    "패시브 로드맵", "스킬 젬", "빌드에 맞는 장비",
    "다음 목표", "죽은 횟수 (이번 구간)",
    "장비 동기화 방법", "마지막 플레이",
  ]);
  for (const r of rows) expect(r.cells).toHaveLength(2);
  const cell = (label: string) => rows.find((r) => r.label === label)?.cells;
  expect(cell("직업·레벨")).toEqual(["몽크 · 레벨 45", "워리어 · 레벨 22"]);
  expect(cell("진행 중인 막")).toEqual(["3막", "2막"]);
  expect(cell("패시브 로드맵")).toEqual(["38 / 112개 찍음", "19 / 104개 찍음"]);
  expect(cell("스킬 젬")).toEqual(["9 / 14개 갖춤", "5 / 11개 갖춤"]);
  expect(cell("빌드에 맞는 장비")).toEqual(["7 / 10칸", "4 / 10칸"]);
  expect(cell("죽은 횟수 (이번 구간)")).toEqual(["2번", "0번"]);
  expect(cell("장비 동기화 방법")).toEqual(["PoB 파일 지켜보기", "빌드 코드로 동기화"]);
  expect(cell("마지막 플레이")).toEqual(["지금", "어제"]);
  expect(rows.flatMap((r) => r.cells).join(" ")).not.toContain("TestChar");
});

test("josaRo follows the last syllable as coach-core text::josa_ro", () => {
  expect(josaRo("번개몽크")).toBe("로");
  expect(josaRo("얼음워리어")).toBe("로");
  expect(josaRo("늑대")).toBe("로");
  expect(josaRo("칼")).toBe("로");
  expect(josaRo("검")).toBe("으로");
  expect(josaRo("Abc")).toBe("(으)로");
  expect(josaRo("")).toBe("(으)로");
});

test("newestOnly drops a reply that comes back after a newer read", async () => {
  const applied: string[] = [];
  const read = newestOnly<string>((v) => applied.push(v));
  let finishOld!: (v: string) => void;
  let finishNew!: (v: string) => void;
  const old = read(new Promise<string>((r) => (finishOld = r)));
  const fresh = read(new Promise<string>((r) => (finishNew = r)));
  finishNew("after the switch");
  await fresh;
  finishOld("before the switch");
  await old;
  expect(applied).toEqual(["after the switch"]);
  // A failed read changes nothing.
  await read(Promise.reject(new Error("no roster")));
  expect(applied).toEqual(["after the switch"]);
  await read(Promise.resolve("next"));
  expect(applied).toEqual(["after the switch", "next"]);
});

describe("switch notices (spec 6.3, 6.4)", () => {
  test("switchLine words a switch from the log with the level that was seen", () => {
    expect(switchLine("얼음워리어", "log", 23)).toBe("얼음워리어로 바꿨어요. 로그에 이 캐릭터의 레벨업(23)이 보였어요.");
    expect(switchLine("검", "log", 5)).toBe("검으로 바꿨어요. 로그에 이 캐릭터의 레벨업(5)이 보였어요.");
  });

  test("switchLine says a death line when the log showed no level", () => {
    expect(switchLine("번개몽크", "log", null)).toBe("번개몽크로 바꿨어요. 로그에 이 캐릭터의 죽음이 보였어요.");
  });

  test("switchLine at start-up says the log's last character", () => {
    expect(switchLine("번개몽크", "startup", null)).toBe("로그를 보니 마지막으로 번개몽크를 했어요. 번개몽크로 바꿨어요.");
    expect(switchLine("검", "startup", 12)).toBe("로그를 보니 마지막으로 검을 했어요. 검으로 바꿨어요.");
  });

  test("startLine follows the name's last syllable", () => {
    expect(startLine("번개몽크")).toBe("지난번 캐릭터 번개몽크로 시작했어요. 다른 캐릭터로 접속했다면 첫 레벨업 때 저절로 바뀌어요.");
    expect(startLine("검")).toBe("지난번 캐릭터 검으로 시작했어요. 다른 캐릭터로 접속했다면 첫 레벨업 때 저절로 바뀌어요.");
  });

  test("shouldShowStartLine only with two or more characters not archived", () => {
    expect(shouldShowStartLine(roster("c1"))).toBe(true);
    expect(shouldShowStartLine(roster("c1", [monk, old]))).toBe(false);
    expect(shouldShowStartLine(roster("c1", [monk]))).toBe(false);
    expect(shouldShowStartLine(roster(null, []))).toBe(false);
  });

  test("undoLabel names the character left", () => {
    expect(undoLabel("번개몽크")).toBe("번개몽크로 되돌리기");
    expect(undoLabel("검")).toBe("검으로 되돌리기");
  });

  test("josaReul follows the last syllable", () => {
    expect(josaReul("번개몽크")).toBe("를");
    expect(josaReul("검")).toBe("을");
    expect(josaReul("TestChar")).toBe("(을)를");
  });
});

describe("pobCell (settings › 캐릭터 PoB 칸)", () => {
  test("a linked file found by the app says so, with its name", () => {
    const cell = pobCell({ state: "linked", fileName: "monk-lightning.xml", textKo: "자동으로 찾음", treeKo: null });
    expect(cell).toEqual({ kind: "linked", head: "자동으로 찾음", fileName: "monk-lightning.xml", action: "바꾸기", note: null });
  });

  test("no file offers to pick one", () => {
    const cell = pobCell(card("c9").pob);
    expect(cell).toEqual({ kind: "none", head: "PoB 파일 없음 · 빌드 코드로 동기화", fileName: null, action: "파일 고르기", note: null });
  });

  test("a file asked about is the question; a missing one says so", () => {
    expect(pobCell({ state: "asking", fileName: "a.xml", textKo: "이 파일이 맞나요?", treeKo: null }).kind).toBe("asking");
    const gone = pobCell({ state: "notFound", fileName: "a.xml", textKo: "파일을 못 찾았어요", treeKo: "패시브 트리는 가져오지 못했어요 · x" });
    expect(gone).toEqual({ kind: "notFound", head: "파일을 못 찾았어요", fileName: "a.xml", action: "다른 파일", note: "패시브 트리는 가져오지 못했어요 · x" });
  });
});

describe("short texts shared by the character screens", () => {
  test("class and level, leaving out what is unknown", () => {
    expect(classLevel("몽크", 45)).toBe("몽크 Lv.45");
    expect(classLevel(null, 12)).toBe("Lv.12");
    expect(classLevel("워리어", 0)).toBe("워리어");
    expect(classLevel(null, 0)).toBe("");
  });

  test("a name with its object particle", () => {
    expect(withReul("번개몽크")).toBe("번개몽크를");
    expect(withReul("얼음워리어")).toBe("얼음워리어를");
    expect(withReul("검")).toBe("검을");
    expect(withReul("TestChar")).toBe("TestChar(을)를");
  });

  test("the build row is the one shown strong", () => {
    const roster: RosterView = { current: "c1", autoSwitch: true, toastOnSwitch: false, characters: [card("c1")], seen: [], hiddenCount: 0 };
    expect(compareRows(roster, NOW).filter((r) => r.strong).map((r) => r.label)).toEqual(["고른 빌드"]);
  });
});

describe("English character screens", () => {
  beforeEach(() => applyLanguage("en"));
  afterEach(() => applyLanguage("ko"));

  test("switch and startup notices never append Korean particles, even to a Hangul name", () => {
    expect(switchLine("Ash", "log", 45)).toBe("Switched to Ash after seeing a level-up (Lv. 45) in the game log.");
    expect(switchLine("Ash", "log", null)).toBe("Switched to Ash after seeing a death in the game log.");
    expect(switchLine("검", "startup", null)).toBe("Switched to 검 — most recently played in your game log.");
    expect(startLine("Ash")).toBe("Started with your previous character, Ash. If you log in on another character, Coach will switch automatically on their first level-up.");
    expect(undoLabel("검")).toBe("Switch back to 검");
    for (const name of ["Ash", "검", "별", "하나"]) {
      expect([josaRo(name), josaReul(name), withReul(name)]).toEqual(["", "", name]);
      expect(tx("characters.settings.archivedNotice", nameParams(name))).toBe(`Archived ${name}.`);
    }
  });

  test("formats cards and comparison cells in the active language", () => {
    const character = { ...monk, name: "Ash", class: "Monk", buildTitle: "Spark", nextTarget: "Speed" };
    const r = roster("c1", [character, card("c2", { lastPlayed: SEC - 90000 }), old]);
    const selected = selectView(r, "c2", NOW);
    expect(selected.startLabel).toBe("Start with This Character");
    expect(selected.cards[0].line).toBe("Monk · Lv. 45 · Act 3");
    expect(selected.cards[0].bars.map((b) => b.text)).toEqual(["38 / 112 allocated", "9 / 14 equipped", "7 / 10 slots"]);
    expect(selected.cards[0].bars[0].aria).toBe("Passive Roadmap: 38 of 112");
    expect(selected.preview).toMatchObject({
      name: "Unnamed Character", line: "Class Unknown · Level Unknown",
      build: "No build selected", lastLine: "Last played Yesterday",
    });
    const rows = compareRows(r, NOW);
    expect(rows.find((r) => r.label === "Deaths (This Stage)")?.cells).toEqual(["2", "—"]);
    expect(rows.find((r) => r.label === "Gear Sync")?.cells).toEqual(["Watch PoB File", "Build Code Sync"]);
    expect(classLevel("Monk", 45)).toBe("Monk Lv. 45");
    expect(JSON.stringify([selected, rows])).not.toMatch(/[가-힣]/);
  });

  test("keeps the localized PoB status and offers the action for each state", () => {
    for (const [state, action] of [["none", "Choose File"], ["asking", null], ["linked", "Change"], ["notFound", "Choose Another"]] as const) {
      expect(pobCell({ state, fileName: null, textKo: "Status", treeKo: null })).toMatchObject({ head: "Status", action });
    }
  });
});
