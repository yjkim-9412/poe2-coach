// The passive tree the 패시브 로드맵 screen draws (public/tree/, made by tools/gen-tree.mjs from GGG's official
// export), and what the build plan and the player's marks make of it.

import type { Marks, ResolvedPlan, ResolvedTarget, Roadmap, StageProgress } from "./types";

export type NodeKind =
  | "small"
  | "notable"
  | "keystone"
  | "jewel"
  | "start"
  | "mastery"
  | "ascSmall"
  | "ascNotable"
  | "ascStart";

/** x, y, w, h in a sprite sheet's pixels. */
export type Rect = [number, number, number, number];
export type SheetName = "skills" | "skillsDisabled" | "frame";

export interface TreeNode {
  index: number;
  id: string;
  hash: number;
  x: number;
  y: number;
  kind: NodeKind;
  name: string;
  stats: string[];
  /** In `skills`; null for nodes without an icon (jewel sockets, starts). */
  iconOn: Rect | null;
  /** In `skillsDisabled`. */
  iconOff: Rect | null;
  ascendancy: string | null;
  /** A main-tree node only this ascendancy can take. */
  needsAscendancy: string | null;
}

export interface TreeEdge {
  a: TreeNode;
  b: TreeNode;
  hidden: boolean;
  /** The circle the export draws the link along; null for a straight line. */
  arc: { x: number; y: number } | null;
}

export interface TreeData {
  commit: string;
  /** Sheet size in pixels; one pixel is 1/scale tree units. */
  sheets: Record<SheetName, { w: number; h: number; scale: number }>;
  /** Unallocated, can allocate, allocated. */
  frames: Partial<Record<NodeKind, [Rect, Rect, Rect]>>;
  classes: { name: string; start: string | null; ascendancies: string[] }[];
  /** The main tree, in tree units. */
  bounds: { minX: number; maxX: number; minY: number; maxY: number };
  nodes: TreeNode[];
  byId: Map<string, TreeNode>;
  edges: TreeEdge[];
  /** Main-tree neighbours, by node index, in index order. */
  links: number[][];
}

type RawNode = [string, number, number, number, NodeKind, number, number[], number, number, string | null, string | null];

export interface RawTree {
  commit: string;
  sheets: TreeData["sheets"];
  rects: Rect[];
  frames: Partial<Record<NodeKind, [number, number, number]>>;
  classes: TreeData["classes"];
  bounds: TreeData["bounds"];
  strings: string[];
  nodes: RawNode[];
  /** [a, b, hidden] or [a, b, hidden, arcX, arcY]. */
  edges: number[][];
}

const OFF_MAIN: ReadonlySet<NodeKind> = new Set(["ascSmall", "ascNotable", "ascStart", "mastery"]);

/** Nodes of the big shared tree: not ascendancy nodes, not masteries. */
export function onMainTree(n: TreeNode): boolean {
  return !OFF_MAIN.has(n.kind);
}

/**
 * What to show so no badge covers another: in the given order, most wanted first, an item is left out when it
 * would sit within `w` across and `h` down of one kept before it. Zooming in spreads them out again.
 */
export function keepApart<T extends { l: number; t: number }>(items: T[], w: number, h: number): T[] {
  const kept: T[] = [];
  for (const it of items) if (kept.every((k) => Math.abs(k.l - it.l) >= w || Math.abs(k.t - it.t) >= h)) kept.push(it);
  return kept;
}

/** A node that costs a passive point: on the main tree and not a class start (see POINTS_NOTE). */
export function isPoint(n: TreeNode): boolean {
  return onMainTree(n) && n.kind !== "start";
}

export function parseTree(raw: RawTree): TreeData {
  const rect = (i: number): Rect | null => (i >= 0 ? raw.rects[i] : null);
  const nodes: TreeNode[] = raw.nodes.map((n, index) => ({
    index,
    id: n[0],
    hash: n[1],
    x: n[2],
    y: n[3],
    kind: n[4],
    name: raw.strings[n[5]],
    stats: n[6].map((s) => raw.strings[s]),
    iconOn: rect(n[7]),
    iconOff: rect(n[8]),
    ascendancy: n[9],
    needsAscendancy: n[10],
  }));
  const links: number[][] = nodes.map(() => []);
  const edges: TreeEdge[] = raw.edges.map(([a, b, hidden, x, y]) => {
    links[a].push(b);
    links[b].push(a);
    return { a: nodes[a], b: nodes[b], hidden: hidden === 1, arc: x === undefined ? null : { x, y } };
  });
  for (const l of links) l.sort((p, q) => p - q);
  const frames: TreeData["frames"] = {};
  for (const [k, r] of Object.entries(raw.frames) as [NodeKind, [number, number, number]][]) {
    frames[k] = [raw.rects[r[0]], raw.rects[r[1]], raw.rects[r[2]]];
  }
  return {
    commit: raw.commit,
    sheets: raw.sheets,
    frames,
    classes: raw.classes,
    bounds: raw.bounds,
    nodes,
    byId: new Map(nodes.map((n) => [n.id, n])),
    edges,
    links,
  };
}

/** Where the tree files are served from, in the app and in `vite`. */
export const TREE_BASE = "/tree/";

let loading: Promise<TreeData> | null = null;

export function loadTree(): Promise<TreeData> {
  loading ??= fetch(`${TREE_BASE}tree.json`)
    .then((r) => {
      if (!r.ok) throw new Error(`패시브 트리 데이터를 읽지 못했어요 (${r.status}).`);
      return r.json() as Promise<RawTree>;
    })
    .then(parseTree)
    .catch((e) => {
      loading = null;
      throw e;
    });
  return loading;
}

/** The start node of the class the ascendancy belongs to. */
export function startFor(tree: TreeData, ascendancyId: string): TreeNode | null {
  const id = ascendancyId.toLowerCase();
  const cls = tree.classes.find((c) => c.ascendancies.some((a) => a.toLowerCase() === id));
  return (cls?.start && tree.byId.get(cls.start)) || null;
}

/**
 * Cheapest way from any of `from` to `to` over main-tree nodes `ok` allows, where nodes in `free` cost nothing
 * and every other node one point. Returns the nodes after the start, `to` included; null when there is no way.
 */
export function cheapestPath(
  tree: TreeData,
  from: Iterable<number>,
  to: number,
  free: ReadonlySet<number>,
  ok: (n: TreeNode) => boolean,
): number[] | null {
  const { dist, prev } = walk(tree, from, free, ok, to);
  if (dist[to] === Infinity) return null;
  const path: number[] = [];
  for (let u = to; prev[u] !== -1; u = prev[u]) path.push(u);
  return path.reverse();
}

/** 0-1 breadth-first walk; stops early once `stopAt` is settled. */
function walk(tree: TreeData, from: Iterable<number>, free: ReadonlySet<number>, ok: (n: TreeNode) => boolean, stopAt = -1) {
  const n = tree.nodes.length;
  const dist = new Array<number>(n).fill(Infinity);
  const prev = new Int32Array(n).fill(-1);
  const deque: number[] = [];
  let head = 0;
  for (const s of from) {
    dist[s] = 0;
    deque.push(s);
  }
  // Zero-cost steps go on `front`, which is emptied before the queue moves on, so nodes settle in cost order.
  const front: number[] = [];
  while (front.length > 0 || head < deque.length) {
    const u = front.length > 0 ? front.pop()! : deque[head++];
    if (u === stopAt) break;
    for (const v of tree.links[u]) {
      const node = tree.nodes[v];
      if (!ok(node)) continue;
      const d = dist[u] + (free.has(v) ? 0 : 1);
      if (d < dist[v]) {
        dist[v] = d;
        prev[v] = u;
        if (free.has(v)) front.push(v);
        else deque.push(v);
      }
    }
  }
  return { dist, prev };
}

export type TargetState = "done" | "next" | "plan" | "locked";

export interface RoadTarget {
  /** 1-based, across all stages. */
  order: number;
  stage: number;
  target: ResolvedTarget;
  node: TreeNode | null;
  state: TargetState;
  /** Checked by hand or in the pasted tree, as the app says. */
  taken: boolean;
  /** Taken in the pasted tree (so the check box cannot undo it). */
  inTree: boolean;
}

export interface RoadStage {
  index: number;
  titleKo: string;
  levels: [number, number];
  targets: RoadTarget[];
  /** Main-tree nodes this stage adds to the route the screen draws, targets included. */
  route: string[];
  /** The route was worked out here (the stage has no PoB tree): drawn and marked 추정, never counted. */
  estimated: boolean;
  /** The app's figures: targets taken, and the stage's PoB tree taken (0/0 without one). */
  progress: StageProgress;
  complete: boolean;
  /** The character is below the stage's first level and has none of its targets. */
  locked: boolean;
}

export interface RoadModel {
  start: TreeNode | null;
  stages: RoadStage[];
  targets: RoadTarget[];
  /** The drawn route's main-tree nodes and the plan's targets, the start excluded. */
  plan: Set<string>;
  /** Taken: the pasted tree and the targets the app counts as taken. */
  mine: Set<string>;
  /** The app's 계획 밖 nodes; empty when it does not count them (see `offCounted`). */
  off: string[];
  /** The same nodes found in the tree, notables before small nodes. */
  offNodes: TreeNode[];
  /** The app counts 계획 밖 only with a pasted tree and a PoB path in some stage. */
  offCounted: boolean;
  /** Taken main-tree points on the drawn route, 계획 밖 ones left out. */
  onRoute: number;
  /** Taken main-tree points: the start and ascendancy nodes are not points. */
  points: number;
  targetsDone: number;
  /** Targets checked by hand that the pasted tree does not have, in plan order. */
  handChecked: string[];
  /** Main-tree points of the drawn route, the start excluded; estimated when `estimated`. */
  planPoints: number;
  /** The level the app worked the next targets out for; 0 while unknown. */
  level: number;
  /** The stage for the level, as the 빌드 가이드 tab's "지금". */
  current: number | null;
  /** What the level-up card names at this level. */
  next: RoadTarget | null;
  /** What the card will name at the next level-up. */
  nextAtLevelUp: RoadTarget | null;
  hasTree: boolean;
  /** Some stage's route was worked out here. */
  estimated: boolean;
  stageOf: Map<string, number>;
  /** A target node's first listing: the plan may name a node again in a later stage. */
  targetOf: Map<string, RoadTarget>;
  /** The step badges on the tree: one per main-tree target node, its first listing, in plan order. */
  badges: RoadTarget[];
  /** Points still needed to take the node from the pasted tree; null without one or without a way. */
  cost: (id: string) => number | null;
}

/**
 * The roadmap screen's model. Every figure the 빌드 가이드 tab also shows (taken targets, stage progress,
 * 계획 밖, the stage for the level, the next target) comes from the app's `roadmap`; this adds only what needs
 * the tree's shape: the class start, the route to draw and the points still needed.
 */
export function buildModel(tree: TreeData, plan: ResolvedPlan, marks: Marks, roadmap: Roadmap): RoadModel {
  const start = startFor(tree, plan.ascendancyId);
  const ok = (n: TreeNode) =>
    onMainTree(n) && (n.kind !== "start" || n === start) && (!n.needsAscendancy || n.needsAscendancy.toLowerCase() === plan.ascendancyId.toLowerCase());
  const flags = new Map(roadmap.targets.map((t) => [t.nodeId, t]));
  const mine = new Set([...(marks.character?.nodes ?? []), ...roadmap.targets.filter((t) => t.taken).map((t) => t.nodeId)]);
  const index = (id: string) => tree.byId.get(id)?.index;
  const mineIdx = new Set([...mine].map(index).filter((i): i is number => i !== undefined));
  const level = roadmap.level;

  const planIdx = new Set<number>(start ? [start.index] : []);
  const stageOf = new Map<string, number>();
  const stages: RoadStage[] = plan.stages.map((s, si) => {
    const before = new Set(planIdx);
    const estimated = s.treeNodes.length === 0 && start !== null;
    const add = (i: number) => planIdx.add(i);
    for (const id of s.treeNodes) {
      const i = index(id);
      if (i !== undefined) add(i);
    }
    for (const t of s.targets) {
      const node = tree.byId.get(t.nodeId);
      if (!node || planIdx.has(node.index)) continue;
      const path = estimated && onMainTree(node) ? cheapestPath(tree, planIdx, node.index, mineIdx, ok) : null;
      (path ?? [node.index]).forEach(add);
    }
    const route = [...planIdx].filter((i) => !before.has(i) && onMainTree(tree.nodes[i])).map((i) => tree.nodes[i].id);
    for (const i of planIdx) if (!before.has(i)) stageOf.set(tree.nodes[i].id, si);
    const progress = roadmap.stages[si] ?? { targetsDone: 0, targetsTotal: s.targets.length, pathTaken: 0, pathTotal: 0 };
    return {
      index: si,
      titleKo: s.titleKo,
      levels: s.levels,
      targets: [],
      route,
      estimated,
      progress,
      complete: progress.targetsTotal > 0 && progress.targetsDone === progress.targetsTotal,
      locked: level > 0 && level < s.levels[0] && progress.targetsDone === 0,
    };
  });

  const targets: RoadTarget[] = [];
  plan.stages.forEach((s, si) => {
    for (const t of s.targets) {
      const flag = flags.get(t.nodeId);
      const taken = flag?.taken ?? false;
      const target: RoadTarget = {
        order: targets.length + 1,
        stage: si,
        target: t,
        node: tree.byId.get(t.nodeId) ?? null,
        state: taken ? "done" : stages[si].locked ? "locked" : "plan",
        taken,
        inTree: flag?.inTree ?? false,
      };
      targets.push(target);
      stages[si].targets.push(target);
      stageOf.set(t.nodeId, stageOf.get(t.nodeId) ?? si);
    }
  });
  const targetOf = new Map<string, RoadTarget>();
  for (const t of targets) if (!targetOf.has(t.target.nodeId)) targetOf.set(t.target.nodeId, t);
  // The app names only targets it does not count as taken.
  const named = (id: string | null) => (id === null ? null : (targetOf.get(id) ?? null));
  const next = named(roadmap.nextTarget);
  if (next) next.state = "next";

  const planIds = new Set([...planIdx].filter((i) => i !== start?.index).map((i) => tree.nodes[i].id));
  for (const t of targets) planIds.add(t.target.nodeId);
  const pointId = (id: string) => {
    const n = tree.byId.get(id);
    return n !== undefined && isPoint(n);
  };
  const mainTaken = [...mine].filter(pointId);
  const off = roadmap.offPlan ?? [];
  const offSet = new Set(off);
  const offNodes = off.map((id) => tree.byId.get(id)).filter((n): n is TreeNode => n !== undefined);
  offNodes.sort((a, b) => Number(a.kind === "small") - Number(b.kind === "small"));

  let dist: number[] | null = null;
  const cost = (id: string): number | null => {
    if (!marks.character) return null;
    if (mine.has(id)) return 0;
    const n = tree.byId.get(id);
    if (!n || !onMainTree(n)) return null;
    dist ??= walk(tree, start ? [start.index, ...mineIdx] : mineIdx, mineIdx, ok).dist;
    return Number.isFinite(dist[n.index]) ? dist[n.index] : null;
  };

  return {
    start,
    stages,
    targets,
    plan: planIds,
    mine,
    off,
    offNodes,
    offCounted: roadmap.offPlan !== null,
    onRoute: mainTaken.filter((id) => planIds.has(id) && !offSet.has(id)).length,
    points: mainTaken.length,
    targetsDone: targets.filter((t) => t.taken).length,
    handChecked: targets.filter((t) => t.taken && !t.inTree).map((t) => t.target.nodeId),
    planPoints: [...planIds].filter(pointId).length,
    level,
    current: roadmap.currentStage,
    next,
    nextAtLevelUp: named(roadmap.nextAtLevelUp),
    hasTree: marks.character !== null,
    estimated: stages.some((s) => s.estimated),
    stageOf,
    targetOf,
    badges: [...targetOf.values()].filter((t) => t.node !== null && onMainTree(t.node)),
    cost,
  };
}

const KIND_LABELS: Record<NodeKind, string> = {
  small: "일반 패시브",
  notable: "주요 패시브",
  keystone: "핵심 패시브",
  jewel: "주얼 소켓",
  start: "시작 지점",
  mastery: "특화",
  ascSmall: "전직 패시브",
  ascNotable: "전직 주요 패시브",
  ascStart: "전직 시작",
};

export function kindLabel(kind: NodeKind): string {
  return KIND_LABELS[kind];
}

/** The plan's Korean name for a target, else the export's English name. */
export function nodeName(model: RoadModel | null, node: TreeNode): string {
  return model?.targetOf.get(node.id)?.target.nameKo ?? node.name;
}

export interface SearchHit {
  node: TreeNode;
  label: string;
  order: number | null;
  /** How many nodes of the tree have this name; the hit is the one nearest the class start. */
  count: number;
}

/** Plan targets first, then keystones and notables, then the rest; by Korean target name or English name.
 *  Nodes that share a name (most small passives do) are listed once. */
export function searchNodes(tree: TreeData, model: RoadModel | null, query: string, limit = 8): SearchHit[] {
  const q = query.trim().toLowerCase();
  if (!q) return [];
  const order = (n: TreeNode) => model?.targetOf.get(n.id)?.order ?? Infinity;
  const rank = (n: TreeNode) => (model?.targetOf.has(n.id) ? 0 : n.kind === "keystone" || n.kind === "notable" ? 1 : 2);
  const from = model?.start ?? { x: 0, y: 0 };
  const far = (n: TreeNode) => Math.hypot(n.x - from.x, n.y - from.y);
  const groups = new Map<string, TreeNode[]>();
  for (const n of tree.nodes) {
    if ((!onMainTree(n) && !model?.targetOf.has(n.id)) || n.kind === "start") continue;
    const label = nodeName(model, n);
    if (!`${label} ${n.name}`.toLowerCase().includes(q)) continue;
    const key = model?.targetOf.has(n.id) ? n.id : `${n.kind}:${label}`;
    groups.set(key, [...(groups.get(key) ?? []), n]);
  }
  return [...groups.values()]
    .map((g) => ({ node: g.reduce((a, b) => (far(b) < far(a) ? b : a)), count: g.length }))
    .sort((a, b) => rank(a.node) - rank(b.node) || order(a.node) - order(b.node) || a.node.name.localeCompare(b.node.name))
    .slice(0, limit)
    .map(({ node, count }) => ({ node, count, label: nodeName(model, node), order: model?.targetOf.get(node.id)?.order ?? null }));
}
