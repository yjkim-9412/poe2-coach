import { describe, expect, it } from "vitest";
import {
  agoText, autoLine, ro, extrasLine, lookForText, particle, reviewFoot, roomText, settingsSteps, sourceLine, syncBar,
  type GearItem, type GearSettings, type GearState, type GearView, type SlotView,
} from "./gear";
import type { ItemVerdict } from "./types";

const NOW = Date.parse("2026-12-20T12:00:00Z");
const SEC = NOW / 1000;

const settings: GearSettings = { method: "code", watchPath: null, watchAuto: true, nudgeLevel: true, nudgeTown: true, after: "app" };

function slot(part: string, over: Partial<SlotView> = {}): SlotView {
  return {
    slot: "gloves", partKo: part, item: null, nameKo: "", metaKo: "", verdict: "fit", verdictKo: "✓ 맞아요",
    reasonKo: "", shortKo: "", mods: [], room: null, changed: false, betterBefore: false, previousKo: null, lookForKo: [],
    canReview: true, ...over,
  };
}

const worn: GearItem = { rarity: "rare", name: null, base: "", itemClass: null, itemLevel: 1, quality: null, corrupted: false, implicits: [], explicits: [], added: [], advanced: false, twoHanded: false };

function view(over: Partial<GearView> = {}): GearView {
  return {
    source: "code", syncedAt: SEC - 10, level: 45, stageKo: "4막~끝",
    slots: [slot("반지 오른쪽", { changed: true, item: { ...worn } }), slot("장갑", { changed: true, betterBefore: true, item: { ...worn } }), slot("보조")],
    flasks: ["a", "b"], charms: ["c"], resists: { source: "pob", sourceKo: "", rows: [] }, priorities: [], keyItemsKo: null, ...over,
  };
}

function state(over: Partial<GearState> = {}): GearState {
  return { id: "c1", view: view(), last: { at: SEC - 10, source: "code", outcome: { kind: "changed", slots: ["ringRight", "gloves"] } }, settings, nudge: null, reviews: {}, nextNudgeLevel: 50,
    pob: { state: "none", fileName: null, textKo: "PoB 파일 없음 · 빌드 코드로 동기화", treeKo: null }, ...over };
}

describe("agoText", () => {
  it("says how long ago in Korean", () => {
    expect(agoText(SEC - 5, NOW)).toBe("방금");
    expect(agoText(SEC - 300, NOW)).toBe("5분 전");
    expect(agoText(SEC - 7200, NOW)).toBe("2시간 전");
    expect(agoText(SEC - 90000, NOW)).toBe("어제");
    expect(agoText(SEC - 3 * 86400, NOW)).toBe("3일 전");
  });
});

describe("particle", () => {
  it("picks by the last syllable", () => {
    expect(particle("장갑", "은", "는")).toBe("은");
    expect(particle("투구", "은", "는")).toBe("는");
  });
});

describe("syncBar", () => {
  it("shows the five states of the canvas", () => {
    expect(syncBar(state(), true, NOW)).toMatchObject({ tone: "busy", title: "동기화하는 중이에요…", sub: "클립보드의 빌드 코드를 읽고 있어요", button: { disabled: true } });

    const changed = syncBar(state(), false, NOW);
    expect(changed.title).toBe("방금 동기화했어요 · 바뀐 장비 2개 (반지 오른쪽, 장갑)");
    expect(changed.sub).toBe("둘 다 앱이 바로 판단했어요 · 장갑은 이전 것이 더 나아요");
    expect(changed.button).toMatchObject({ label: "바뀐 것 보기", action: "showChanges" });

    const same = syncBar(state({ last: { at: SEC - 10, source: "code", outcome: { kind: "unchanged" } } }), false, NOW);
    expect(same).toMatchObject({ title: "방금 동기화했어요 · 바뀐 장비 없음", sub: "AI를 부르지 않았어요", button: { label: "지금 동기화", primary: false } });

    const due = syncBar(state({ view: view({ syncedAt: SEC - 7200 }), nudge: { why: { kind: "level", gained: 5 }, titleKo: "", lineKo: "", hintKo: "" } }), false, NOW);
    expect(due).toMatchObject({ tone: "due", title: "레벨이 5 올랐어요 · 2시간 전 동기화", sub: "장비를 바꿨다면 다시 동기화해 주세요" });

    const failed = syncBar(state({ last: { at: SEC, source: "code", outcome: { kind: "failed", reasonKo: "클립보드에 빌드 코드가 없어요", hintKo: "pob.co.kr에서 '코드 복사'를 누른 뒤 다시 해 주세요 · 지난 장비 목록은 그대로 있어요" } } }), false, NOW);
    expect(failed).toMatchObject({ tone: "error", title: "클립보드에 빌드 코드가 없어요", button: { label: "다시 동기화" } });
  });

  it("says when nothing was synced yet", () => {
    expect(syncBar(state({ view: null, last: null }), false, NOW).title).toBe("아직 동기화하지 않았어요");
  });

  it("says saved after one evaluated item went in", () => {
    const saved = syncBar(state({ last: { at: SEC - 10, source: "item", outcome: { kind: "changed", slots: ["gloves"] } } }), false, NOW);
    expect(saved.title).toMatch(/^방금 저장했어요 · /);
  });

  it("offers a new sync once the changes were looked at", () => {
    const seen = syncBar(state(), false, NOW, true);
    expect(seen.title).toBe("방금 동기화했어요 · 바뀐 장비 2개 (반지 오른쪽, 장갑)");
    expect(seen.button).toMatchObject({ label: "지금 동기화", action: "sync", primary: false });
  });
});

describe("lines", () => {
  it("say where the gear came from", () => {
    expect(sourceLine(view(), settings)).toBe("빌드 코드 (pob.co.kr) · 레벨 45 기준 · 장비 2곳 · 플라스크 2 · 부적 1");
    expect(sourceLine(view({ source: "file" }), { ...settings, watchPath: "C:\\Builds\\내 몽크.xml" })).toMatch(/^XML 파일 \(내 몽크\.xml\)/);
    expect(extrasLine(view())).toBe("플라스크 2개 · 부적 1개는 목록에만 있고 판단하지 않아요");
  });

  it("say how syncing goes on by itself", () => {
    expect(autoLine({ ...settings, method: "file", watchPath: "a.xml" })).toBe("자동 동기화: XML 파일이 바뀌면 바로");
    expect(autoLine(settings)).toBe("자동 동기화: 없음 · 레벨 5마다, 마을·은신처에서 알려 드려요");
  });

  it("walk through the settings", () => {
    expect(settingsSteps(settings, 50)).toEqual([
      "pob.co.kr에서 내 캐릭터 코드를 복사하고, 내 장비 탭에서 '지금 동기화'를 눌러요.",
      "레벨 50이 되거나 마을·은신처에 들어가면 '다시 동기화할 때예요'라고 알려 드려요.",
      "동기화 뒤 바뀐 장비는 앱이 바로 판단하고, AI 리뷰는 누른 장비만 받아요.",
    ]);
    expect(settingsSteps({ ...settings, method: "file", watchPath: null, nudgeLevel: false, nudgeTown: false, after: "ai" }, null)).toEqual([
      "지켜볼 XML 파일을 먼저 골라 주세요.",
      "다시 동기화하라는 알림은 보내지 않아요.",
      "동기화 뒤 바뀐 장비마다 AI 리뷰까지 받아요.",
    ]);
    expect(settingsSteps({ ...settings, nudgeTown: false }, 55)[1]).toBe("레벨 55가 되면 '다시 동기화할 때예요'라고 알려 드려요.");
    expect(settingsSteps(settings, null)[1]).toBe("레벨이 5 오르거나 마을·은신처에 들어가면 '다시 동기화할 때예요'라고 알려 드려요.");
    expect(settingsSteps({ ...settings, nudgeLevel: false }, 50)[1]).toBe("마을·은신처에 들어가면 '다시 동기화할 때예요'라고 알려 드려요.");
  });

  it("describe the free room and the review", () => {
    expect(roomText(3, 3)).toBe("가득 참");
    expect(roomText(1, 3)).toBe("2자리 남음");
    expect(lookForText(slot("장갑", { lookForKo: ["최대 생명력", "원소 저항"] }))).toBe("최대 생명력, 원소 저항");
    expect(lookForText(slot("장갑"))).toBe("없음 — 이 장비를 유지하세요");
    const verdict: ItemVerdict = { verdict: "fit", good_mods: [], weak_mods: [], orb: "없음", orb_reason: "", summary: "" };
    expect(reviewFoot({ state: "none" }, NOW)).toBe("10초 안팎 · 이 아이템은 아직 저장된 리뷰가 없어요");
    expect(reviewFoot({ state: "saved", verdict, model: "Claude", at: "2026-12-19T10:00:00Z" }, NOW)).toBe("저장된 리뷰 · 어제 · 같은 아이템이라 AI를 다시 부르지 않았어요");
    expect(reviewFoot({ state: "answered", verdict, model: "Claude", at: "2026-12-20T12:00:00Z" }, NOW)).toBe("판단: Claude · 방금 · 다음에 이 아이템을 보면 저장된 리뷰를 보여 드려요");
  });
});

describe("ro", () => {
  it("picks 로 or 으로 by the last sound", () => {
    expect(["장갑", "신발", "허리띠", "반지 오른쪽"].map((w) => w + ro(w))).toEqual(["장갑으로", "신발로", "허리띠로", "반지 오른쪽으로"]);
  });
});
