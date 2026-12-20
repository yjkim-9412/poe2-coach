import { tx } from "../../shared/i18n";
// Draws the main passive tree on a canvas: the whole tree dim, then the recommended tree in blue and the
// player's tree in gold (off-plan nodes red), split by the compare slider.

import { useEffect, useRef } from "react";
import { isPoint, onMainTree, type RoadModel, type TreeData, type TreeEdge, type TreeNode } from "../../shared/tree";
import { sheetUrl } from "./parts";

export type TreeMode = "cmp" | "all" | "mine" | "plan";

/** Screen position of tree point (x, y): (x·z + px, y·z + py). */
export interface Camera {
  z: number;
  px: number;
  py: number;
}

export const ZOOM_MIN = 0.025;
export const ZOOM_MAX = 0.7;
/** Below this zoom nodes are dots. */
const DETAIL_ZOOM = 0.07;

const BG = "#0d0c0a";
const BASE_EDGE = "#3d382e";
const BASE_DOT = "#5a5244";
const TONE = { plan: "#68AAEC", mine: "#E8B85C", off: "#EE7054" } as const;
const GLOW = { plan: "rgba(70, 140, 230, 0.28)", mine: "rgba(230, 170, 70, 0.3)", off: "rgba(230, 90, 60, 0.3)" } as const;

interface Sheets {
  skills: HTMLImageElement;
  skillsDisabled: HTMLImageElement;
  frame: HTMLImageElement;
}

let sheets: Promise<Sheets> | null = null;

function loadSheets(): Promise<Sheets> {
  const one = (name: keyof Sheets) =>
    new Promise<HTMLImageElement>((resolve, reject) => {
      const img = new Image();
      img.onload = () => resolve(img);
      img.onerror = () => reject(new Error(tx("roadmap.tree.imageLoadError", { name })));
      img.src = sheetUrl(name);
    });
  sheets ??= Promise.all([one("skills"), one("skillsDisabled"), one("frame")]).then(([skills, skillsDisabled, frame]) => ({
    skills,
    skillsDisabled,
    frame,
  }));
  return sheets;
}

interface DrawInput {
  tree: TreeData;
  model: RoadModel;
  cam: Camera;
  mode: TreeMode;
  split: number;
  selected: string | null;
}

/** Half the frame width in tree units: the node's radius. */
function nodeRadius(tree: TreeData, n: TreeNode): number {
  const f = tree.frames[n.kind]?.[0];
  return f ? f[2] / tree.sheets.frame.scale / 2 : 60;
}

interface Layer {
  nodes: TreeNode[];
  edges: TreeEdge[];
}

const layerCache = new WeakMap<RoadModel, Record<"plan" | "mine" | "off", Layer>>();

/** What the recommended and the player's trees draw; it changes with the model, not with the camera. */
function layersOf(tree: TreeData, model: RoadModel) {
  const cached = layerCache.get(model);
  if (cached) return cached;
  const start = model.start;
  const off = new Set(model.off);
  const withStart = (set: ReadonlySet<string>) => (id: string) => set.has(id) || id === start?.id;
  const inPlan = withStart(model.plan);
  const taken = withStart(model.mine);
  const points = (ids: Iterable<string>) =>
    [...ids].map((id) => tree.byId.get(id)).filter((n): n is TreeNode => !!n && isPoint(n));
  const edges = tree.edges.filter((e) => !e.hidden);
  const mineEdges = edges.filter((e) => taken(e.a.id) && taken(e.b.id));
  const touchesOff = (e: TreeEdge) => off.has(e.a.id) || off.has(e.b.id);
  const layers = {
    plan: { nodes: points(model.plan), edges: edges.filter((e) => inPlan(e.a.id) && inPlan(e.b.id)) },
    off: { nodes: points(model.off), edges: mineEdges.filter(touchesOff) },
    mine: { nodes: points([...model.mine].filter((id) => !off.has(id))), edges: mineEdges.filter((e) => !touchesOff(e)) },
  };
  layerCache.set(model, layers);
  return layers;
}

/** The main-tree node under screen point (x, y), if any. */
export function nodeAt(tree: TreeData, cam: Camera, x: number, y: number): TreeNode | null {
  const tx = (x - cam.px) / cam.z;
  const ty = (y - cam.py) / cam.z;
  let best: TreeNode | null = null;
  let bestD = Infinity;
  for (const n of tree.nodes) {
    if (!onMainTree(n)) continue;
    const d = Math.hypot(n.x - tx, n.y - ty);
    const reach = Math.max(nodeRadius(tree, n), 14 / cam.z);
    if (d < reach && d < bestD) {
      best = n;
      bestD = d;
    }
  }
  return best;
}

function draw(ctx: CanvasRenderingContext2D, w: number, h: number, input: DrawInput, img: Sheets | null) {
  const { tree, model, cam, mode, split, selected } = input;
  const { z, px, py } = cam;
  ctx.fillStyle = BG;
  ctx.fillRect(0, 0, w, h);

  const margin = 260;
  const x0 = -px / z - margin;
  const x1 = (w - px) / z + margin;
  const y0 = -py / z - margin;
  const y1 = (h - py) / z + margin;
  const inView = (n: TreeNode) => n.x >= x0 && n.x <= x1 && n.y >= y0 && n.y <= y1;
  const sx = (x: number) => x * z + px;
  const sy = (y: number) => y * z + py;
  const detail = z >= DETAIL_ZOOM && img !== null;
  const unit = 1 / tree.sheets.frame.scale;

  const edges = tree.edges.filter((e) => !e.hidden && (inView(e.a) || inView(e.b)));

  const tracePath = (list: TreeEdge[]) => {
    ctx.beginPath();
    for (const e of list) {
      if (e.arc) {
        const { x: cx, y: cy } = e.arc;
        const r = (Math.hypot(e.a.x - cx, e.a.y - cy) + Math.hypot(e.b.x - cx, e.b.y - cy)) / 2;
        const a1 = Math.atan2(e.a.y - cy, e.a.x - cx);
        const a2 = Math.atan2(e.b.y - cy, e.b.x - cx);
        const dl = ((a2 - a1 + 3 * Math.PI) % (2 * Math.PI)) - Math.PI;
        const [st, en] = dl > 0 ? [a1, a1 + dl] : [a1 + dl, a1];
        ctx.moveTo(sx(cx + r * Math.cos(st)), sy(cy + r * Math.sin(st)));
        ctx.arc(sx(cx), sy(cy), r * z, st, en);
      } else {
        ctx.moveTo(sx(e.a.x), sy(e.a.y));
        ctx.lineTo(sx(e.b.x), sy(e.b.y));
      }
    }
  };

  const sprite = (sheet: HTMLImageElement, r: [number, number, number, number], n: TreeNode) => {
    const dw = r[2] * unit * z;
    const dh = r[3] * unit * z;
    ctx.drawImage(sheet, r[0], r[1], r[2], r[3], sx(n.x) - dw / 2, sy(n.y) - dh / 2, dw, dh);
  };

  const drawNode = (n: TreeNode, look: 0 | 1 | 2) => {
    if (!img) return;
    const icon = look === 0 ? n.iconOff : n.iconOn;
    if (icon) sprite(look === 0 ? img.skillsDisabled : img.skills, icon, n);
    const frame = tree.frames[n.kind]?.[look];
    if (frame) sprite(img.frame, frame, n);
  };

  // One path per colour: at overview zoom thousands of nodes are dots.
  const dots = (nodes: TreeNode[], color: string) => {
    ctx.fillStyle = color;
    ctx.beginPath();
    for (const n of nodes) {
      const r = Math.max(1.4, (n.kind === "keystone" ? 54 : n.kind === "notable" ? 38 : 22) * z);
      ctx.moveTo(sx(n.x) + r, sy(n.y));
      ctx.arc(sx(n.x), sy(n.y), r, 0, Math.PI * 2);
    }
    ctx.fill();
  };

  // The whole tree, untaken.
  ctx.lineCap = "round";
  ctx.strokeStyle = BASE_EDGE;
  ctx.lineWidth = Math.max(1, 11 * z);
  tracePath(edges);
  ctx.stroke();
  const base: TreeNode[] = [];
  for (const n of tree.nodes) {
    if (!onMainTree(n) || !inView(n)) continue;
    if (n.kind === "start") {
      const mineStart = n === model.start;
      ctx.strokeStyle = mineStart ? "#8A6A2C" : "#2E2A22";
      ctx.lineWidth = Math.max(1.5, 14 * z);
      ctx.beginPath();
      ctx.arc(sx(n.x), sy(n.y), Math.max(6, 120 * z), 0, Math.PI * 2);
      ctx.stroke();
      continue;
    }
    if (detail) drawNode(n, 0);
    else base.push(n);
  }
  dots(base, BASE_DOT);

  const layers = layersOf(tree, model);
  const layer = ({ nodes, edges: lines }: Layer, tone: keyof typeof TONE, look: 0 | 1 | 2) => {
    const edgeList = lines.filter((e) => inView(e.a) || inView(e.b));
    if (edgeList.length) {
      ctx.strokeStyle = GLOW[tone];
      ctx.lineWidth = Math.max(4, 36 * z);
      tracePath(edgeList);
      ctx.stroke();
      ctx.strokeStyle = TONE[tone];
      ctx.lineWidth = Math.max(1.6, 15 * z);
      tracePath(edgeList);
      ctx.stroke();
    }
    const here = nodes.filter(inView);
    if (!detail) return dots(here, TONE[tone]);
    ctx.strokeStyle = TONE[tone];
    ctx.lineWidth = Math.max(1.5, 9 * z);
    for (const n of here) {
      ctx.beginPath();
      ctx.arc(sx(n.x), sy(n.y), nodeRadius(tree, n) * z + ctx.lineWidth / 2, 0, Math.PI * 2);
      ctx.stroke();
      drawNode(n, look);
    }
  };

  const drawPlan = () => layer(layers.plan, "plan", 1);
  const drawMine = () => {
    layer(layers.off, "off", 2);
    layer(layers.mine, "mine", 2);
  };

  if (mode === "cmp") {
    const cut = (w * split) / 100;
    ctx.save();
    ctx.beginPath();
    ctx.rect(0, 0, cut, h);
    ctx.clip();
    drawMine();
    ctx.restore();
    ctx.save();
    ctx.beginPath();
    ctx.rect(cut, 0, w - cut, h);
    ctx.clip();
    drawPlan();
    ctx.restore();
  } else {
    if (mode !== "mine") drawPlan();
    if (mode !== "plan") drawMine();
  }

  const sel = selected ? tree.byId.get(selected) : undefined;
  if (sel && onMainTree(sel) && inView(sel)) {
    ctx.strokeStyle = "#FFFFFF";
    ctx.lineWidth = 2;
    ctx.beginPath();
    ctx.arc(sx(sel.x), sy(sel.y), Math.max(8, nodeRadius(tree, sel) * z + 6), 0, Math.PI * 2);
    ctx.stroke();
  }
}

/** Fills its parent; redraws on the next frame whenever an input changes. */
export function TreeCanvas(props: DrawInput & { label: string }) {
  const canvas = useRef<HTMLCanvasElement>(null);
  const latest = useRef(props);
  const images = useRef<Sheets | null>(null);
  const frame = useRef(0);

  latest.current = props;

  const schedule = () => {
    if (frame.current) return;
    frame.current = requestAnimationFrame(() => {
      frame.current = 0;
      const el = canvas.current;
      const ctx = el?.getContext("2d");
      if (!el || !ctx) return;
      const dpr = window.devicePixelRatio || 1;
      const w = el.clientWidth;
      const h = el.clientHeight;
      // Hidden while another roadmap view shows.
      if (!w || !h) return;
      if (el.width !== Math.round(w * dpr) || el.height !== Math.round(h * dpr)) {
        el.width = Math.round(w * dpr);
        el.height = Math.round(h * dpr);
      }
      ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
      draw(ctx, w, h, latest.current, images.current);
    });
  };

  useEffect(() => {
    let live = true;
    loadSheets()
      .then((s) => {
        if (!live) return;
        images.current = s;
        schedule();
      })
      // Without the sheets the tree is still drawn, as dots.
      .catch(() => {});
    const el = canvas.current;
    const ro = el ? new ResizeObserver(schedule) : null;
    if (el) ro?.observe(el);
    return () => {
      live = false;
      ro?.disconnect();
      cancelAnimationFrame(frame.current);
      frame.current = 0;
    };
  }, []);

  useEffect(schedule, [props.tree, props.model, props.cam, props.mode, props.split, props.selected]);

  return <canvas ref={canvas} className="tree-canvas" role="img" aria-label={props.label} />;
}
