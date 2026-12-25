import { describe, expect, it } from "vitest";
import { buildModel, cheapestPath, keepApart, onMainTree, parseTree, searchNodes, startFor, type RawTree } from "./tree";
import type { Marks, ResolvedPlan, ResolvedStage, Roadmap } from "./types";
import passivesJson from "../../crates/coach-core/data/passives.json?raw";
import treeJson from "../../public/tree/tree.json?raw";

// S is the build's class start, O another class's. Two ways lead from S to the notable c: S-a-b-c and S-d-c.
//   S - a - b - c - e
//   S - d ----- c
//   S - f - O - e      (through another class's start: never a way)
const IDS = ["S", "a", "b", "c", "d", "e", "f", "O", "asc1"];
const KINDS = ["start", "small", "small", "notable", "small", "notable", "small", "start", "ascNotable"] as const;
const LINKS = [["S", "a"], ["a", "b"], ["b", "c"], ["S", "d"], ["d", "c"], ["c", "e"], ["S", "f"], ["f", "O"], ["O", "e"]];

const RAW: RawTree = {
  commit: "test",
  sheets: { skills: { w: 1, h: 1, scale: 0.5 }, skillsDisabled: { w: 1, h: 1, scale: 0.5 }, frame: { w: 1, h: 1, scale: 0.5 } },
  rects: [[0, 0, 1, 1]],
  frames: { small: [0, 0, 0] },
  classes: [
    { name: "Monk", start: "S", ascendancies: ["Monk3"] },
    { name: "Other", start: "O", ascendancies: ["Other1"] },
  ],
  bounds: { minX: 0, maxX: 10, minY: 0, maxY: 10 },
  strings: IDS.map((id) => `Node ${id}`),
  nodes: IDS.map((id, i) => [id, i, i, 0, KINDS[i], i, [], -1, -1, KINDS[i] === "ascNotable" ? "Monk3" : null, null]),
  edges: LINKS.map(([a, b]) => [IDS.indexOf(a), IDS.indexOf(b), 0]),
};
const tree = parseTree(RAW);

function stage(levels: [number, number], targets: string[], treeNodes: string[] = []): ResolvedStage {
  return {
    titleKo: `레벨 ${levels[0]}`,
    levels,
    targets: targets.map((nodeId) => ({ nodeId, nameEn: `Node ${nodeId}`, nameKo: nodeId === "c" ? "씨 노드" : null, noteKo: null })),
    treeNodes,
    skills: [],
    slots: [],
    tipsKo: [],
  };
}

function plan(stages: ResolvedStage[]): ResolvedPlan {
  return {
    plan: { name: "테스트", researched_by: "test", sources: [], patch: "0.4", ascendancy: "Monk3", summary_ko: "" },
    ascendancyId: "Monk3",
    stages,
  };
}

const TWO_STAGES = plan([stage([1, 12], ["c"]), stage([13, 24], ["e", "asc1"])]);

function marks(character: string[] | null): Marks {
  return { targets_done: [], gems_done: [], character: character && { nodes: character, level: null, unknown: 0 } };
}

/** What the app's roadmap says; a test gives what it needs, the rest is "nothing taken, level unknown". */
function said(p: ResolvedPlan, over: Partial<Roadmap> & { taken?: string[]; inTree?: string[] } = {}): Roadmap {
  const { taken = [], inTree = [], ...rest } = over;
  return {
    stages: p.stages.map((s) => ({
      targetsDone: s.targets.filter((t) => taken.includes(t.nodeId)).length,
      targetsTotal: s.targets.length,
      pathTaken: 0,
      pathTotal: s.treeNodes.length,
    })),
    targets: p.stages.flatMap((s) => s.targets.map((t) => ({ nodeId: t.nodeId, taken: taken.includes(t.nodeId), inTree: inTree.includes(t.nodeId) }))),
    offPlan: null,
    level: 0,
    currentStage: null,
    nextTarget: null,
    nextAtLevelUp: null,
    gems: [0, 0],
    gemStages: [],
    ...rest,
  };
}

describe("the route the screen draws", () => {
  it("takes the shortest way from the class start to each target, stage by stage", () => {
    const m = buildModel(tree, TWO_STAGES, marks(null), said(TWO_STAGES));
    expect(m.start?.id).toBe("S");
    expect(m.stages[0].route).toEqual(["d", "c"]);
    expect(m.stages[1].route).toEqual(["e"]);
    expect(m.stages.every((s) => s.estimated)).toBe(true);
    expect(m.planPoints).toBe(3);
    expect(m.plan.has("asc1")).toBe(true);
    expect(m.plan.has("S")).toBe(false);
  });

  it("follows the way the player already went when that costs fewer new points", () => {
    const m = buildModel(tree, TWO_STAGES, marks(["a", "b"]), said(TWO_STAGES));
    expect(new Set(m.stages[0].route)).toEqual(new Set(["a", "b", "c"]));
    expect(m.onRoute).toBe(2);
  });

  it("uses a stage's PoB tree as it is", () => {
    const withTree = plan([stage([1, 12], ["c"], ["a", "b", "c"])]);
    const m = buildModel(tree, withTree, marks(null), said(withTree));
    expect(new Set(m.stages[0].route)).toEqual(new Set(["a", "b", "c"]));
    expect(m.stages[0].estimated).toBe(false);
  });

  it("never walks through another class's start", () => {
    const path = cheapestPath(tree, [tree.byId.get("f")!.index], tree.byId.get("e")!.index, new Set(), (n) => onMainTree(n) && n.id !== "O");
    expect(path?.map((i) => tree.nodes[i].id)).toEqual(["S", "d", "c", "e"]);
  });

  it("knows the points still needed from the pasted tree", () => {
    const m = buildModel(tree, TWO_STAGES, marks(["f"]), said(TWO_STAGES));
    expect(m.cost("c")).toBe(2);
    expect(m.cost("e")).toBe(3);
    expect(m.cost("f")).toBe(0);
  });
});

describe("the app's figures on the screen", () => {
  it("calls nothing off-plan by an estimated route: only the nodes the app names", () => {
    const none = buildModel(tree, TWO_STAGES, marks(["f"]), said(TWO_STAGES));
    expect([none.off, none.offCounted]).toEqual([[], false]);
    const named = buildModel(tree, TWO_STAGES, marks(["d", "c", "f"]), said(TWO_STAGES, { taken: ["c"], inTree: ["c"], offPlan: ["f"] }));
    expect([named.off, named.offCounted]).toEqual([["f"], true]);
    expect(named.offNodes.map((n) => n.id)).toEqual(["f"]);
    expect([named.onRoute, named.points, named.targetsDone]).toEqual([2, 3, 1]);
  });

  it("takes the next targets and the stage for the level from the app, and locks stages the level has not reached", () => {
    const m = buildModel(tree, TWO_STAGES, marks(null), said(TWO_STAGES, { level: 5, currentStage: 0, nextTarget: "c", nextAtLevelUp: "c" }));
    expect([m.next?.target.nodeId, m.nextAtLevelUp?.target.nodeId, m.current]).toEqual(["c", "c", 0]);
    expect(m.targets.map((t) => t.state)).toEqual(["next", "locked", "locked"]);
    expect(m.stages[1].locked).toBe(true);
  });

  it("names no next target when the app names none, even with targets left", () => {
    const m = buildModel(tree, TWO_STAGES, marks(null), said(TWO_STAGES));
    expect(m.next).toBeNull();
    expect(m.targets.map((t) => t.state)).toEqual(["plan", "plan", "plan"]);
  });

  it("shows each stage's progress as the app counts it", () => {
    const m = buildModel(tree, TWO_STAGES, marks(null), said(TWO_STAGES, { taken: ["c"] }));
    expect(m.stages[0].progress).toEqual({ targetsDone: 1, targetsTotal: 1, pathTaken: 0, pathTotal: 0 });
    expect(m.stages[0].complete).toBe(true);
    expect(m.targets[0].taken).toBe(true);
    expect(m.targets[0].inTree).toBe(false);
    expect([m.mine.has("c"), m.handChecked]).toEqual([true, ["c"]]);
    expect(m.cost("e")).toBeNull();
    expect(m.hasTree).toBe(false);
  });
});

describe("a node the plan names in more than one stage", () => {
  // The build guide may list a node again in a later stage; the tree has one place for it and one step number.
  const AGAIN = plan([stage([1, 12], ["c"]), stage([13, 24], ["e", "c"])]);

  it("is the node's first listing: its step number and its stage", () => {
    const m = buildModel(tree, AGAIN, marks(null), said(AGAIN));
    expect(m.targets.map((t) => t.order)).toEqual([1, 2, 3]);
    expect([m.targetOf.get("c")?.order, m.targetOf.get("c")?.stage, m.stageOf.get("c")]).toEqual([1, 0, 0]);
  });

  it("gets one badge on the tree", () => {
    const m = buildModel(tree, AGAIN, marks(null), said(AGAIN));
    expect(m.badges.map((t) => [t.target.nodeId, t.order])).toEqual([["c", 1], ["e", 2]]);
  });
});

describe("badges zoomed out", () => {
  it("leaves out a badge that would cover one shown before it", () => {
    const at = (l: number, t: number) => ({ l, t });
    const kept = keepApart([at(0, 0), at(10, 5), at(50, 0), at(0, 30), at(-20, -20)], 34, 24);
    expect(kept).toEqual([at(0, 0), at(50, 0), at(0, 30)]);
  });
});

describe("finding nodes", () => {
  it("finds the class start by ascendancy, ignoring case", () => {
    expect(startFor(tree, "monk3")?.id).toBe("S");
    expect(startFor(tree, "Nobody1")).toBeNull();
  });

  it("puts plan targets first and searches their Korean names", () => {
    const m = buildModel(tree, TWO_STAGES, marks(null), said(TWO_STAGES));
    const hits = searchNodes(tree, m, "node");
    expect(hits[0].order).toBe(1);
    expect(searchNodes(tree, m, "씨")[0].node.id).toBe("c");
    expect(hits.some((h) => h.node.id === "S")).toBe(false);
  });
});

describe("the generated tree (public/tree/tree.json)", () => {
  const real = parseTree(JSON.parse(treeJson) as RawTree);

  it("lists nodes that share a name once, with how many there are", () => {
    const hits = searchNodes(real, null, "armour and evasion");
    expect(hits.filter((h) => h.node.name === "Armour and Evasion")).toHaveLength(1);
    expect(hits.find((h) => h.node.name === "Armour and Evasion")?.count).toBeGreaterThan(1);
  });

  it("shows node text without the export's markup", () => {
    expect(real.byId.get("AscendancyMonk3Notable1")?.stats).toEqual(["Grants Skill: Keeper of the Flame"]);
    const marked = real.nodes.flatMap((n) => [n.name, ...n.stats]).filter((s) => /<[^>]*>|[{}]/.test(s));
    expect(marked).toEqual([]);
  });

  it("knows every node of the bundled game data", () => {
    const passives = JSON.parse(passivesJson) as { id: string }[];
    expect(passives.filter((p) => !real.byId.has(p.id))).toEqual([]);
  });

  it("reaches a Monk notable from the Monk start", () => {
    const start = startFor(real, "Monk3")!;
    const target = real.nodes.find((n) => n.name === "Life from Death" && onMainTree(n))!;
    const path = cheapestPath(real, [start.index], target.index, new Set(), (n) => onMainTree(n) && (n.kind !== "start" || n === start));
    expect(path).not.toBeNull();
    expect(path!.length).toBeGreaterThan(3);
    expect(path!.length).toBeLessThan(40);
  });
});
