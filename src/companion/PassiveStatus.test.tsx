import { renderToStaticMarkup } from "react-dom/server";
import { expect, it } from "vitest";
import type { Marks } from "../shared/types";
import { GuideCard } from "../overlay/GuideCard";
import { PassiveStatus } from "./PassiveStatus";

const passive = {
  imported: true, watching: true, count: 5, latest: "능력치 할당", time: "16:01:06", warning: null,
};

function status(p: Marks["passive"]) {
  return renderToStaticMarkup(<PassiveStatus marks={{
    targets_done: [], gems_done: [], character: { level: 5, nodes: [], unknown: 0 }, passive: p,
  }} />);
}

it("가져온 트리 기준 레벨과 로그로 확인한 변경을 구분한다", () => {
  const text = status(passive);
  for (const label of ["연동 중", "PoB Lv.5", "로그 반영 5개", "능력치 할당", "16:01:06"]) {
    expect(text).toContain(label);
  }
});

it("기준 트리가 없거나 캐릭터가 모호하면 동기화 범위를 알린다", () => {
  const partial = status({ ...passive, imported: false });
  expect(partial).toContain("변경만 표시");
  expect(partial).not.toContain("PoB Lv.");
  const paused = status({ ...passive, watching: false, warning: "여러 캐릭터" });
  expect(paused).toContain("여러 캐릭터");
  expect(paused).not.toContain("연동 중");
});

it("이름이 같은 연속 노드는 오버레이에 로드맵 번호도 보여준다", () => {
  const guide = { title: "Lv.10", now: "스킬", next: null, target: "능력치 · 민첩", pinned: true, key: "Ctrl+F3", levelUp: false };
  for (const n of [10, 11]) {
    const html = renderToStaticMarkup(<GuideCard folded={false} guide={{ ...guide, targetOrder: n }} />);
    expect(html).toContain("#" + n + " 능력치 · 민첩");
  }
});
