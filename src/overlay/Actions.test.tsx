import { renderToStaticMarkup } from "react-dom/server";
import { expect, test } from "vitest";
import type { AiPart, Card as CardData, Comparison, GemGoal, Guide, ItemVerdict } from "../shared/types";
import { Card } from "./Card";
import { GuideCard } from "./GuideCard";
import { Alert, isAlert, type AlertCard } from "./Alert";

const comparison: Comparison = {
  state: "ready", slot: "무기", savedAt: 123,
  current: { copied: true, name: "서리 날개", base: "단궁", rarity: "rare", itemLevel: 7, quality: 0, corrupted: false, implicits: [], mods: ["공격 속도 8% 증가"] },
  lines: [
    { kind: "gained", text: "화염 피해 1~5 추가", before: null, after: "화염 피해 1~5 추가" },
    { kind: "lost", text: "공격 속도 8% 증가", before: "공격 속도 8% 증가", after: null },
    { kind: "changed", text: "민첩 +5 → +7", before: "민첩 +5", after: "민첩 +7" },
  ],
};

function overlay(ai: AiPart, value: Comparison = comparison, strong = false) {
  const card: CardData = {
    kind: "itemResult", ai, comparison: value, evalKey: "F4", detailedKey: "Shift+F4", referenceKey: "Ctrl+F4",
    item: {
      itemClass: "활", rarity: "magic", name: null, base: "조잡한 활", itemLevel: 5, quality: null, corrupted: false,
      implicits: [], explicits: [], advanced: true,
    },
    stageTitle: "첫 단계", mods: [], openSlots: { prefix: 0, suffix: 0, any: 0 },
    app: {
      strong: strong ? { kind: "highTier" } : null, fit: "fit", keyNumbers: [], lineKo: "원하는 옵션이 붙어 있어요",
      orbOdds: [], highTierKo: "", shortOrb: null, notesKo: [],
    },
  };
  return renderToStaticMarkup(<Card card={card} />);
}

test("the analysis indicator also appears for strong items and never reports a percentage", () => {
  for (const strong of [false, true]) {
    const waiting = overlay({ state: "waiting" }, comparison, strong);
    expect(waiting).toContain('class="card-title analysis-indicator" role="status"');
    expect(waiting).toContain("AI 분석 중");
    expect(waiting).toContain('class="analysis-mark"');
    expect(waiting).toContain('class="analysis-track"');
    expect(waiting).toContain('role="timer" aria-live="off">0초');
    expect(waiting).not.toContain("aria-valuenow");
    expect(waiting.includes("강력 추천")).toBe(strong);
  }
});

test("quick, failed, answered and cached cards never show a running analysis", () => {
  const verdict: ItemVerdict = { verdict: "fit", good_mods: [], weak_mods: [], orb: "없음", orb_reason: "", summary: "추천" };
  const states: AiPart[] = [
    { state: "off" }, { state: "failed", messageKo: "시간 초과" },
    { state: "answered", reused: false, verdict }, { state: "answered", reused: true, verdict },
  ];
  for (const state of states) {
    const html = overlay(state);
    expect(html).not.toContain("analysis-indicator");
    expect(html).not.toContain('role="timer"');
  }
});

test("the inline comparison and the actual configured action keys stay in the click-through overlay", () => {
  const quick = overlay({ state: "off" });
  expect(quick).toContain("서리 날개");
  expect(quick).toContain("Ctrl+F4</kbd> 내 장비로 복귀");
  expect(quick).not.toContain("동기화 기준");
  expect(quick).not.toContain("민첩 +7");
  expect(quick).toContain("얻음</strong>화염 피해 1~5 추가");
  expect(quick).toContain("잃음</strong>공격 속도 8% 증가");
  expect(quick).toContain("Shift+F4</kbd> AI 교체 비교");
  expect(quick).toContain("F4</kbd> 닫기");
  expect(quick).not.toContain("<button");
  const waiting = overlay({ state: "waiting" });
  expect(waiting).toContain("AI 답변 대기 중");
  expect(waiting).toContain("화염 피해 1~5 추가");
  expect(waiting).not.toContain("Shift+F4");
  const retry = overlay({ state: "failed", messageKo: "시간 초과" });
  expect(retry).toContain("Shift+F4</kbd> AI 재시도");
  expect(retry).toContain("복사 장비");
  expect(retry).toContain("민첩 +7");
});

test("a deferred comparison does not hide the verdict or invent a gear baseline", () => {
  const html = overlay({ state: "off" }, { state: "deferred", reason: "반지 위치 선택 필요" });
  expect(html).toContain("비교 보류 · 반지 위치 선택 필요");
  expect(html).toContain("원하는 옵션이 붙어 있어요");
  expect(html).not.toContain("장착 중");
  expect(html).toContain("Ctrl+F4</kbd> 이 카드와 비교");
});

test("the folded guide keeps the current goal and labels the pin and key", () => {
  const guide: Guide = {
    title: "Lv.6 · 1막 · 번개 화살로 출발", now: "얼어붙는 포화 · Lv.6", next: "천둥의 전령 · Lv.10",
    target: "공격 피해", pinned: true, key: "Ctrl+F3", levelUp: false,
  };
  const open = renderToStaticMarkup(<GuideCard guide={guide} folded={false} />);
  expect(open).toContain(guide.title);
  expect(open).toContain("천둥의 전령");
  expect(open).toContain("공격 피해");
  expect(open).toContain("고정</span> · <kbd>Ctrl+F3</kbd>");
  const folded = renderToStaticMarkup(<GuideCard guide={guide} folded />);
  expect(folded).toContain("guide folded");
  expect(folded).toContain(guide.now);
  const level = renderToStaticMarkup(<GuideCard guide={{ ...guide, pinned: false, key: "", levelUp: true }} folded={false} />);
  expect(level).toContain("레벨업 · 지금 할 일");
  expect(level).toContain("20초");
  expect(level).not.toContain("<kbd>");
});

test("the replacement decision is independent of candidate fit and never inferred from it", () => {
  const verdict: ItemVerdict = { verdict: "fit", good_mods: [], weak_mods: [], orb: "없음", orb_reason: "", summary: "적합" };
  const answered = (swap?: ItemVerdict["swap"]): AiPart => ({ state: "answered", verdict: { ...verdict, swap }, reused: true });
  for (const choice of ["equip", "keep", "check"] as const) {
    const html = overlay(answered({ choice, reason: "속도 차이를 확인해요." }));
    expect(html).toContain({ equip: "교체 추천", keep: "기준 유지", check: "판단 보류" }[choice]);
    expect(html).toContain("같은 장비 조합");
    expect(html).toContain("속도 차이를 확인해요.");
    expect(html).toContain("복사한 기준");
    expect(html.indexOf("복사한 기준")).toBeLessThan(html.indexOf("교체 후보"));
    expect(html.indexOf("민첩 +5")).toBeLessThan(html.indexOf("민첩 +7"));
    expect(html).not.toContain("강력 추천");
    expect(html).not.toContain("<button");
  }
  expect(overlay(answered())).toContain("교체 의견 없음");
  expect(overlay(answered({ choice: "equip", reason: "교체" }), { state: "deferred", reason: "부위" })).not.toContain("교체 추천");
});

test("no explicit modifier differences and a synced baseline are marked separately", () => {
  if (comparison.state !== "ready") throw Error();
  const html = overlay({ state: "waiting" }, { ...comparison, current: { ...comparison.current, copied: false }, lines: [] });
  expect(html).toContain("비교한 옵션 차이 없음");
  expect(html).toContain("내 장비");
  expect(html).not.toContain("복사 장비");
  expect(html).not.toContain("Ctrl+F4");
  expect(html).toContain("동기화 기준");
  const synced = overlay({ state: "off" }, { ...comparison, current: { ...comparison.current, copied: false } });
  expect(synced).toContain("다른 장비 복사 후 <kbd>Ctrl+F4</kbd> 이 카드와 비교");
  expect(synced).not.toContain("내 장비로 복귀");
});

const skillGoal: GemGoal = {
  name: "연발 사격", nameEn: "Barrage", level: 14, uncutLevel: 5, spirit: false, needSkill: true,
  supports: [], hole: null, replaces: null, sockets: [], hint: null,
};
const herald: GemGoal = { ...skillGoal, name: "천둥의 전령", nameEn: "Herald of Thunder", level: 10, uncutLevel: 4, spirit: true, hint: "정신력 30을 확보하면 켭니다" };
const socket = (name: string, nameEn: string, done: boolean) => ({ name, nameEn, done });
const armament: GemGoal = {
  ...herald, level: 10, needSkill: false, hint: null, hole: 3,
  supports: [{ name: "원소 병기 II", nameEn: "Elemental Armament II", uncutLevel: 2 }],
  sockets: [socket("범위 집중", "Concentrated Area", true), socket("혹독", "Embitter", false), socket("원소 병기 II", "Elemental Armament II", false)],
};
const rows = (html: string) => html.match(/<li class="gem-line/g)?.length ?? 0;

function gems(props: Partial<Guide> = {}, folded = false) {
  const guide: Guide = {
    title: "Lv.12 · 1막 · 번개 화살로 출발", targetOrder: 14, target: "공격 피해", now: "천둥의 전령 · Lv.10", next: null,
    key: "F3", pinned: false, levelUp: true, nextKey: "Shift+F3", doneKey: "Ctrl+F3",
    gems: { level: 12, now: [herald, armament], soon: [skillGoal], later: null },
    ...props,
  };
  return renderToStaticMarkup(<GuideCard guide={guide} folded={folded} />);
}

test("the card names one gem to equip, where it goes, and the uncut gem it needs", () => {
  const html = gems({ selected: 1 });
  for (const text of ["지금 끼울 젬 2 / 2", "<strong>원소 병기 II</strong>", "천둥의 전령에 끼우기", "미가공 보조 젬 2레벨 이상",
    "홈이 2개뿐이면 하위 쥬얼러 오브를 먼저 써요.", "Ctrl+F3</kbd> 끼웠어요", "Shift+F3</kbd> 다음 젬", "F3</kbd> 닫기", "#14 공격 피해",
    "Lv.14에 끼울 젬 1개"]) expect(html).toContain(text);
  // The skill's sockets in order: one in, one still open, and the one to act on.
  expect(html.match(/class="gem-socket( \w+)?"/g)).toEqual(['class="gem-socket skill"', 'class="gem-socket done"', 'class="gem-socket open"', 'class="gem-socket here"']);
  expect(html.match(/aria-current="true"/g)).toHaveLength(1);
  expect(html).not.toContain("<button");
  const skill = gems();
  expect(skill).toContain("미가공 정신력 젬 4레벨 이상");
  expect(skill).toContain("스킬 창의 빈 칸에 끼우기");
  expect(skill).toContain("정신력 30을 확보하면 켭니다");
});

test("a swap shows the gem to take out, and warns when both look alike", () => {
  const swap: GemGoal = { ...armament, replaces: { name: "원소 병기 I", nameEn: "Elemental Armament I" } };
  const html = gems({ gems: { level: 12, now: [swap], soon: [], later: null } });
  expect(html).toContain("지금 바꿀 젬 1 / 1");
  expect(html).toContain("원소 병기 I 빼고 끼우기");
  expect(html).toContain("원소 병기 I 젬과 그림이 같아요. 이름 끝의 II 표시를 확인하세요.");
  expect(html).not.toContain("쥬얼러 오브");
  const other = gems({ gems: { level: 12, now: [{ ...swap, replaces: { name: "혹독", nameEn: "Embitter" } }], soon: [], later: null } });
  expect(other).toContain("혹독 빼고 끼우기");
  expect(other).not.toContain("그림이 같아요");
});

test("tiers carry their numeral, since the game gives them one picture", () => {
  expect(gems({ selected: 1 })).toContain("<b>II</b>");
  expect(gems()).not.toMatch(/gem-pic square[^>]*>.{0,900}?<\/svg><b>/);
});

test("the next gems wrap around to skipped ones and the rest is counted", () => {
  const now = ["하나", "둘", "셋", "넷", "다섯", "여섯"].map((name) => ({ ...skillGoal, name, nameEn: name }));
  const html = gems({ selected: 4, gems: { level: 14, now, soon: [], later: null } });
  expect(html).toContain("지금 끼울 젬 5 / 6");
  expect(rows(html)).toBe(3);
  expect(html.indexOf("여섯")).toBeLessThan(html.indexOf("하나"));
  expect(html).toContain("2개 더");
});

test("with nothing left for now, the card lists what to have ready for the coming level", () => {
  const soon = [skillGoal, { ...armament, level: 15 }];
  const html = gems({ gems: { level: 12, now: [], soon, later: null } });
  for (const text of ["Lv.14에 끼울 젬", "2레벨 남음", "미리 모아 두세요", "미가공 스킬 젬 5레벨 이상", "Lv.15 · 미가공 보조 젬 2레벨 이상"]) expect(html).toContain(text);
  expect(html).not.toContain("끼웠어요");
  expect(html).not.toContain("다음 젬");
});

test("a level that is not known is never made up", () => {
  const html = gems({ gems: { level: 12, now: [{ ...armament, supports: [{ name: "제압", nameEn: "Lockdown", uncutLevel: null }] }], soon: [], later: null } });
  expect(html).toContain("필요한 미가공 젬 레벨은 확인되지 않았어요.");
  expect(html).not.toContain("혈통");
  expect(gems({ gems: { level: 12, now: [{ ...skillGoal, uncutLevel: null }], soon: [], later: null } })).toContain("전직이나 장비가 주는 스킬이면");
});

test("empty, undo and folded gem guides have safe actions", () => {
  const empty = { level: 30, now: [], soon: [], later: null };
  expect(gems({ gems: empty })).toContain("예정된 젬이 없어요");
  expect(gems({ gems: empty })).not.toContain("Ctrl+F3");
  expect(gems({ gems: { ...empty, later: { ...skillGoal, level: 40 } } })).toContain("다음 젬은 Lv.40 · 연발 사격");
  expect(gems({ gems: empty, undo: "천둥의 전령" })).toContain("Shift+F3</kbd> 되돌리기");
  // After a mark the done key is still for the gem on show, never for the one just marked.
  const marked = gems({ undo: "혹독" });
  expect(marked).toContain("✓ 혹독 끼움");
  expect(marked).toContain("Ctrl+F3</kbd> 끼웠어요");
  expect(marked).toContain("Shift+F3</kbd> 되돌리기");
  expect(gems({ warning: "저장 실패" })).toContain("저장 실패");
  expect(gems({}, true)).not.toContain("Ctrl+F3");
});

test("a level guide uses the native deadline and manual guides retain their own timeout", () => {
  expect(gems()).toContain('aria-live="off">20초');
  expect(gems({ remainingSeconds: 8 })).toContain('aria-live="off">8초');
  expect(gems({ remainingSeconds: 7 }, true)).toContain("레벨업 7초");
  expect(gems({ levelUp: false })).toContain('aria-live="off">10초');
  expect(gems({ pinned: true, remainingSeconds: 19 })).toContain("고정 · 19초");
  expect(gems({ pinned: true, levelUp: false, remainingSeconds: null })).toContain('aria-live="off">고정');
});

test("a synced record is named on the card", () => {
  const html = gems({ gemSync: { skills: 7, links: 4, at: 100, level: 17, warning: null } });
  expect(html).toContain("장착 확인 · Lv.17 · 스킬 7개 · 보조 연결 4개");
});

test("a finished verdict reads as a rail and a pill, and a waiting card has none", () => {
  const quick = overlay({ state: "off" }, { state: "deferred", reason: "기준 없음" });
  expect(quick).toContain('class="card tone-fit"');
  expect(quick).toContain('class="card-title verdict fit-fit">');
  const waiting = overlay({ state: "waiting" });
  expect(waiting).not.toContain("tone-");
  expect(waiting).not.toContain("verdict");
});

test("an answered card keeps the detailed key in place, dimmed, since it no longer closes the card", () => {
  const verdict: ItemVerdict = { verdict: "fit", good_mods: [], weak_mods: [], orb: "없음", orb_reason: "", summary: "추천" };
  const answered = overlay({ state: "answered", reused: false, verdict });
  expect(answered).toContain('class="ai-action used"><kbd>Shift+F4</kbd> AI 평가 완료');
  expect(answered).toContain("F4</kbd> 닫기");
});

test("a card with a lifetime shows its countdown from where its time really is", () => {
  const card: CardData = { kind: "noItem" };
  const html = renderToStaticMarkup(<Card card={card} life={{ seconds: 8, since: performance.now() - 3000 }} />);
  expect(html).toMatch(/class="countdown" aria-hidden="true" style="--seconds:8s;--elapsed:-3(\.\d+)?s"/);
  expect(renderToStaticMarkup(<Card card={card} />)).not.toContain("countdown");
});

test("what the coach raised by itself is one line; repeated deaths with AI advice keep a full card", () => {
  const levelUp = { kind: "levelUp", level: 6, gems: [{ nameKo: "얼어붙는 포화", nameEn: "Freezing Salvo", uncutLevel: null, supports: [] }, { nameKo: "천둥의 전령", nameEn: "Herald of Thunder", uncutLevel: null, supports: [] }], nextTarget: null } as unknown as CardData;
  expect(isAlert(levelUp)).toBe(true);
  const html = renderToStaticMarkup(<Alert card={levelUp as AlertCard} />);
  expect(html).toContain('class="card alert"');
  expect(html).toContain("Lv.6");
  expect(html).toContain("패시브 +1 · 새 젬 얼어붙는 포화 외 1");
  const death = { kind: "repeatedDeath", count: 3, advice: null } as unknown as CardData;
  expect(isAlert(death)).toBe(true);
  expect(isAlert({ ...death, advice: "저항을 올려요" } as CardData)).toBe(false);
  expect(isAlert({ kind: "noItem" })).toBe(false);
});
