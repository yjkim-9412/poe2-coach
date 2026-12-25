import { renderToStaticMarkup } from "react-dom/server";
import { expect, test } from "vitest";
import type { BoardGem, BoardSkill, ResolvedPlan, Roadmap, StageGems } from "../../shared/types";
import { GemsView, startStage } from "./GemsView";

const gem = (name: string, nameEn: string, over: Partial<BoardGem> = {}): BoardGem =>
  ({ gameId: nameEn, name, nameEn, uncutLevel: 2, state: "done", order: null, replaces: null, ...over });
const skill = (base: BoardGem, supports: BoardGem[], over: Partial<BoardSkill> = {}): BoardSkill => ({ ...base, spirit: false, level: 31, supports, ...over });

const plan = { stages: [[1, 30], [31, 60], [61, 80]].map((levels, i) => ({ levels, titleKo: `단계 ${i + 1}` })) } as unknown as ResolvedPlan;
const now: StageGems = {
  skills: [
    skill(gem("얼음 화살", "Ice Shot"), [
      gem("빠른 공격 I", "Rapid Attacks I"),
      gem("원소 병기 II", "Elemental Armament II", { state: "now", order: 1, uncutLevel: 4, replaces: { name: "원소 병기 I", nameEn: "Elemental Armament I" } }),
      gem("혹독", "Embitter", { state: "now", order: 2 }),
    ]),
    skill(gem("연막", "Shroud", { state: "later" }), [gem("혹독", "Embitter", { state: "later" })], { level: 41 }),
    skill(gem("피뢰침", "Lightning Rod"), []),
  ],
  gone: [{ name: "포화", nameEn: "Barrage" }],
};
const roadmap = { level: 36, currentStage: 1, gems: [3, 9], gemStages: [{ skills: [], gone: [] }, now, { skills: [], gone: [] }] } as unknown as Roadmap;
const view = (r: Roadmap | null) => renderToStaticMarkup(<GemsView plan={plan} roadmap={r} onMark={() => {}} onSupport={() => {}} />);

test("the board opens on the current stage with the first gem to do explained step by step", () => {
  const html = view(roadmap);
  expect(html).toContain("지금 할 일 2개 · Lv.41부터 2개 더");
  expect(html).toContain("Lv.31–60 · 현재");
  expect(html).toContain("<b>2레벨</b> 2개");
  expect(html).toContain("<b>4레벨</b> 1개");
  expect(html).toContain("1 / 2");
  const steps = html.slice(html.indexOf("<ol>"), html.indexOf("</ol>"));
  expect(steps).toContain("미가공 보조 젬 4레벨 이상을 우클릭해요.");
  expect(steps).toContain("‘원소 병기 II’ 이름을 확인");
  expect(steps).toContain("얼음 화살에서 원소 병기 I 젬을 빼고 그 홈에 끼워요.");
  expect(html).toContain("원소 병기 I 젬과 그림이 같아요");
  expect(html).toContain("끼웠어요</button>");
  expect(html).toContain("<s>포화</s>");
  expect(html).toContain("하위 쥬얼러 오브");
});

test("each support keeps its socket and says what to do with it", () => {
  const html = view(roadmap);
  expect(html.match(/gb-cell support state-\w+/g)).toEqual(["done", "now", "now", "later"].map((s) => "gb-cell support state-" + s));
  // Five sockets a skill: three supports leave two empty, one leaves four, none leaves five.
  expect(html.match(/gb-none/g)).toHaveLength(11);
  for (const tag of ["끼움", "교체", "끼우기", "Lv.41부터"]) expect(html).toContain(`<span class="gb-tag">${tag}</span>`);
});

test("without a stage for the level, the last one begun opens; before any level, the first", () => {
  expect(startStage(plan, { currentStage: null, level: 90 })).toBe(2);
  expect(startStage(plan, { currentStage: null, level: 0 })).toBe(0);
  expect(startStage(plan, { currentStage: 1, level: 36 })).toBe(1);
});

test("a build without gems and a view still loading say so", () => {
  expect(view(null)).toContain("불러오는 중");
  expect(view({ ...roadmap, gemStages: [] })).toContain("젬 계획이 없어요");
});
