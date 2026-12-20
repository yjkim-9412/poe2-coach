import { tx, useLanguage } from "../../shared/i18n";
// 트리: the real passive tree with the recommended tree and the player's tree, a compare slider, order numbers.

import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { keepApart, kindLabel, nodeName, onMainTree, searchNodes, type RoadModel, type TargetState, type TreeData, type TreeNode } from "../../shared/tree";
import { nameOf } from "../../shared/format";
import { NodeIcon } from "./parts";
import { nodeAt, TreeCanvas, ZOOM_MAX, ZOOM_MIN, type Camera, type TreeMode } from "./TreeCanvas";
import { offUncounted, StageStrip, costText, lookOf, noNextText, offNames, statText, type NodeState } from "./shared";

const modeOptions = (): [TreeMode, string][] => [
  ["cmp", tx("roadmap.tree.modes.cmp")],
  ["all", tx("roadmap.tree.modes.all")],
  ["mine", tx("roadmap.tree.modes.mine")],
  ["plan", tx("roadmap.tree.modes.plan")],
];

/** The step number's pill, with a little room around it (.rm-num). */
const BADGE_W = 34;
const BADGE_H = 24;

/** Zoom that shows node icons comfortably. */
const FOCUS_ZOOM = 0.17;

type MarkState = TargetState | "off";

function nodeState(model: RoadModel, id: string): NodeState {
  const t = model.targetOf.get(id);
  if (t) return t.state;
  if (model.off.includes(id)) return "off";
  if (model.plan.has(id)) return model.mine.has(id) ? "routeDone" : "route";
  return model.mine.has(id) ? "taken" : "none";
}

export interface Focus {
  id: string;
  nonce: number;
}

export function TreeView({
  tree,
  model,
  focus,
  onOpenStage,
  onOpenPipeline,
}: {
  tree: TreeData;
  model: RoadModel;
  focus: Focus | null;
  onOpenStage: (index: number) => void;
  onOpenPipeline: () => void;
}) {
  const viewport = useRef<HTMLDivElement>(null);
  // With nothing taken yet the left half of the compare view would be empty, so start on the recommended tree.
  const [pickedMode, setMode] = useState<TreeMode | null>(null);
  const mode = pickedMode ?? (model.hasTree || model.targets.some((t) => t.taken) ? "cmp" : "plan");
  const [split, setSplit] = useState(55);
  const [cam, setCam] = useState<Camera | null>(null);
  const [pickedNode, setSelected] = useState<string | null>(null);
  const selected = pickedNode ?? model.next?.target.nodeId ?? null;
  const [q, setQ] = useState("");
  const drag = useRef<{ split: true } | { x: number; y: number; px: number; py: number } | null>(null);
  const moved = useRef(false);

  const size = () => ({ w: viewport.current?.clientWidth ?? 800, h: viewport.current?.clientHeight ?? 600 });

  const center = useCallback((n: TreeNode, z: number) => {
    const { w, h } = size();
    setCam({ z, px: w / 2 - n.x * z, py: h / 2 - n.y * z });
  }, []);

  const show = useCallback(
    (id: string) => {
      setSelected(id);
      setQ("");
      const n = tree.byId.get(id);
      if (n && onMainTree(n)) center(n, Math.max(cam?.z ?? 0, FOCUS_ZOOM));
    },
    [tree, cam, center],
  );

  const fit = () => {
    const { w, h } = size();
    const b = tree.bounds;
    const z = Math.min(w / (b.maxX - b.minX), h / (b.maxY - b.minY)) * 0.96;
    setCam({ z, px: w / 2 - ((b.minX + b.maxX) / 2) * z, py: h / 2 - ((b.minY + b.maxY) / 2) * z });
  };

  const zoomBy = (f: number, at?: { x: number; y: number }) =>
    setCam((c) => {
      if (!c) return c;
      const { w, h } = size();
      const p = at ?? { x: w / 2, y: h / 2 };
      const z = Math.min(ZOOM_MAX, Math.max(ZOOM_MIN, c.z * f));
      return { z, px: p.x - (p.x - c.px) * (z / c.z), py: p.y - (p.y - c.py) * (z / c.z) };
    });

  // First view: the next target, else the class start.
  useEffect(() => {
    if (cam) return;
    const first = [model.next?.node, model.start].find((n): n is TreeNode => !!n && onMainTree(n));
    if (first) center(first, FOCUS_ZOOM);
    else fit();
    // Only once, when the tree first shows: later changes keep the player's view.
  }, [cam, model, center]);

  useEffect(() => {
    if (focus) show(focus.id);
    // A new request each time the nonce changes.
  }, [focus?.nonce]);

  // Wheel zoom needs a listener that may cancel scrolling the page.
  useEffect(() => {
    const el = viewport.current;
    if (!el) return;
    const onWheel = (e: WheelEvent) => {
      e.preventDefault();
      const r = el.getBoundingClientRect();
      zoomBy(Math.exp(-e.deltaY * 0.0015), { x: e.clientX - r.left, y: e.clientY - r.top });
    };
    el.addEventListener("wheel", onWheel, { passive: false });
    return () => el.removeEventListener("wheel", onWheel);
  }, []);

  const down = (e: React.PointerEvent) => {
    if (!cam) return;
    if ((e.target as Element).closest("[data-split]")) {
      drag.current = { split: true };
      moved.current = true;
      return;
    }
    drag.current = { x: e.clientX, y: e.clientY, px: cam.px, py: cam.py };
    moved.current = false;
  };
  const move = (e: React.PointerEvent) => {
    const d = drag.current;
    if (!d) return;
    if ("split" in d) {
      const r = viewport.current!.getBoundingClientRect();
      setSplit(Math.min(92, Math.max(8, ((e.clientX - r.left) / r.width) * 100)));
      return;
    }
    const dx = e.clientX - d.x;
    const dy = e.clientY - d.y;
    if (Math.abs(dx) + Math.abs(dy) > 4) moved.current = true;
    if (moved.current) setCam((c) => c && { ...c, px: d.px + dx, py: d.py + dy });
  };
  const up = (e: React.PointerEvent) => {
    const d = drag.current;
    drag.current = null;
    if (d && !("split" in d) && !moved.current && cam && e.target instanceof HTMLCanvasElement) {
      const r = viewport.current!.getBoundingClientRect();
      const n = nodeAt(tree, cam, e.clientX - r.left, e.clientY - r.top);
      if (n && n.kind !== "start") setSelected(n.id);
    }
    setTimeout(() => (moved.current = false), 0);
  };
  const onKey = (e: React.KeyboardEvent) => {
    if (e.target !== viewport.current) return;
    const step = 80;
    const pan: Record<string, [number, number]> = {
      ArrowLeft: [step, 0],
      ArrowRight: [-step, 0],
      ArrowUp: [0, step],
      ArrowDown: [0, -step],
    };
    if (pan[e.key]) {
      e.preventDefault();
      const [dx, dy] = pan[e.key];
      setCam((c) => c && { ...c, px: c.px + dx, py: c.py + dy });
    } else if (e.key === "+" || e.key === "=") zoomBy(1.25);
    else if (e.key === "-") zoomBy(0.8);
  };
  const splitKey = (e: React.KeyboardEvent) => {
    const d = e.key === "ArrowLeft" ? -4 : e.key === "ArrowRight" ? 4 : 0;
    if (d) {
      e.preventDefault();
      e.stopPropagation();
      setSplit((s) => Math.min(92, Math.max(8, s + d)));
    }
  };

  // Panning re-renders this view on every frame; the search only changes with its inputs.
  const locale = useLanguage();
  const hits = useMemo(() => searchNodes(tree, model, q), [tree, model, q, locale]);
  const cmp = mode === "cmp";
  const { w, h } = size();
  const cut = (w * split) / 100;

  // The next target first, then the selected node, off-plan nodes and the steps in order; a badge that would
  // cover one before it waits for a closer zoom. They are drawn in reverse, so the next target's tag lies on top.
  const rank = (m: { node: TreeNode; state: MarkState }) =>
    m.state === "next" ? 0 : m.node.id === selected ? 1 : m.state === "off" ? 2 : 3;
  const marks = cam
    ? keepApart(
        [
          ...model.badges.map((t) => ({ node: t.node!, state: t.state as MarkState, order: t.order, num: String(t.order) })),
          ...model.offNodes
            .filter((node) => node.kind === "notable" || node.kind === "keystone")
            .map((node) => ({ node, state: "off" as MarkState, order: 0, num: "!" })),
        ]
          .map((m) => ({ ...m, l: cam.px + m.node.x * cam.z, t: cam.py + m.node.y * cam.z }))
          .filter((m) => m.l > -40 && m.t > -40 && m.l < w + 40 && m.t < h + 40)
          .filter((m) => {
            const side = cmp ? (m.l < cut ? "mine" : "plan") : mode;
            if (mode === "all") return true;
            if (side === "mine") return m.state === "done" || m.state === "next" || m.state === "off";
            return m.state !== "off";
          })
          .sort((a, b) => rank(a) - rank(b) || a.order - b.order),
        BADGE_W,
        BADGE_H,
      )
        .map((m) => ({ ...m, look: cmp && m.l >= cut && m.state === "done" ? "plan" : m.state }))
        .reverse()
    : [];

  const sel = selected ? tree.byId.get(selected) : undefined;
  const selState = sel ? nodeState(model, sel.id) : "none";
  const selTarget = sel ? model.targetOf.get(sel.id) : undefined;
  const selStage = sel ? model.stageOf.get(sel.id) : undefined;
  const selCost = sel ? model.cost(sel.id) : null;
  const note = selTarget?.target.noteKo
    ? { title: tx("roadmap.tree.noteBuild"), text: selTarget.target.noteKo }
    : selState === "off"
      ? { title: tx("roadmap.tree.noteCoach"), text: tx("roadmap.tree.noteOffPlan") }
      : selState === "route"
        ? { title: tx("roadmap.tree.noteCoach"), text: tx("roadmap.tree.noteRoute") }
        : null;

  const next = model.next;
  const nextCost = next ? model.cost(next.target.nodeId) : null;

  return (
    <div className="rm-tree">
      <div className="rm-tree-row">
        <section className="rm-tree-main" aria-label={tx("roadmap.tree.sectionAria")}>
          <div className="rm-toolbar">
            <div className="rm-seg" role="group" aria-label={tx("roadmap.tree.modesAria")}>
              {modeOptions().map(([k, label]) => (
                <button key={k} type="button" aria-pressed={mode === k} onClick={() => setMode(k)}>
                  {label}
                </button>
              ))}
            </div>
            <div className="rm-search">
              <label htmlFor="rm-node-q" className="visually-hidden">
                {tx("roadmap.tree.searchLabel")}
              </label>
              <input
                id="rm-node-q"
                type="search"
                placeholder={tx("roadmap.tree.searchPlaceholder")}
                value={q}
                onChange={(e) => setQ(e.target.value)}
                onKeyDown={(e) => {
                  if (e.key === "Enter" && hits[0]) show(hits[0].node.id);
                  if (e.key === "Escape") setQ("");
                }}
              />
              {q.trim() !== "" && hits.length === 0 && (
                <div className="rm-hits">
                  <p className="small muted rm-nohit">{tx("roadmap.tree.searchNoHit")}</p>
                </div>
              )}
              {hits.length > 0 && (
                <div className="rm-hits">
                  {hits.map((h) => (
                    <button key={h.node.id} type="button" onClick={() => show(h.node.id)}>
                      {h.order !== null && `#${h.order} `}
                      {h.label}
                      {h.label !== h.node.name && <span className="rm-en"> {h.node.name}</span>}
                      {h.count > 1 && <span className="rm-en"> {"· " + tx("roadmap.tree.searchMultiCount", { count: h.count })}</span>}
                    </button>
                  ))}
                </div>
              )}
            </div>
            <div className="rm-zoom">
              <button type="button" aria-label={tx("roadmap.tree.zoomOut")} onClick={() => zoomBy(0.8)}>
                −
              </button>
              <button type="button" aria-label={tx("roadmap.tree.zoomIn")} onClick={() => zoomBy(1.25)}>
                +
              </button>
              <button type="button" onClick={fit}>
                {tx("roadmap.tree.fitAll")}
              </button>
              {next?.node && onMainTree(next.node) && (
                <button type="button" className="rm-go" onClick={() => show(next.target.nodeId)}>
                  {tx("roadmap.tree.goToNext")}
                </button>
              )}
            </div>
          </div>

          <div
            ref={viewport}
            className="rm-viewport"
            tabIndex={0}
            aria-label={tx("roadmap.tree.viewportAria")}
            onPointerDown={down}
            onPointerMove={move}
            onPointerUp={up}
            onPointerLeave={() => (drag.current = null)}
            onKeyDown={onKey}
          >
            {cam && (
              <TreeCanvas
                tree={tree}
                model={model}
                cam={cam}
                mode={mode}
                split={split}
                selected={selected}
                label={tx("roadmap.tree.canvasAria", { points: model.points, planPoints: model.planPoints })}
              />
            )}

            {marks.map((m) => (
              <button
                key={`${m.state}-${m.node.id}`}
                type="button"
                className={`rm-mark look-${m.look}${m.node.id === selected ? " selected" : ""}`}
                style={{ left: m.l - 22, top: m.t - 22 }}
                aria-label={`${nodeName(model, m.node)} — ${tx(`roadmap.tree.nodeState.${m.state}`)}`}
                onClick={() => {
                  if (!moved.current) setSelected(m.node.id);
                }}
              >
                {m.state === "next" && mode !== "mine" && (
                  <>
                    <span className="rm-pulse" aria-hidden="true" />
                    <span className="rm-next-tag" aria-hidden="true">
                      {tx(nextCost !== null ? "roadmap.tree.nextBadgeWithCost" : "roadmap.tree.nextBadge", { cost: nextCost })}
                    </span>
                  </>
                )}
                <span className="rm-num" aria-hidden="true">
                  {m.num}
                </span>
              </button>
            ))}

            {cmp && (
              <>
                <div className="rm-split-line" style={{ left: `${split}%` }} />
                <span className="rm-side mine" style={{ right: `calc(${100 - split}% + 12px)` }}>
                  {tx("roadmap.tree.splitMine", { points: model.points })}
                </span>
                <span className="rm-side plan" style={{ left: `calc(${split}% + 12px)` }}>
                  {tx("roadmap.tree.splitPlan", { points: model.planPoints })}
                </span>
                <button
                  type="button"
                  data-split="1"
                  className="rm-split-knob"
                  style={{ left: `${split}%` }}
                  aria-label={tx("roadmap.tree.splitAria")}
                  onKeyDown={splitKey}
                >
                  <svg aria-hidden="true" width="22" height="22" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.5" strokeLinecap="round" strokeLinejoin="round">
                    <path d="M9 6 L3 12 L9 18" />
                    <path d="M15 6 L21 12 L15 18" />
                  </svg>
                </button>
              </>
            )}

            <div className="rm-legend" aria-hidden="true">
              <span>
                <i className="ring mine" />
                {tx("roadmap.tree.legend.taken")}
              </span>
              <span>
                <i className="ring plan" />
                {tx("roadmap.tree.legend.plan")}
              </span>
              <span>
                <i className="num">{next?.order ?? "#"}</i>
                {tx("roadmap.tree.legend.next")}
              </span>
              <span>
                <i className="ring off" />
                {tx("roadmap.tree.legend.off")}
              </span>
              <span className="hint">{cmp ? tx("roadmap.tree.legend.hintCompare") : tx("roadmap.tree.legend.hintDefault")}</span>
            </div>
          </div>
          <p className="rm-foot">
            {tx("roadmap.tree.footer", { commit: tree.commit.slice(0, 7) })}
            {model.estimated && " · " + tx("roadmap.tree.footerEstimated")}
          </p>
        </section>

        <aside className="rm-aside">
          {sel && (
            <section className="rm-card" aria-label={tx("roadmap.tree.selectedCardAria")}>
              <div className="rm-node-head">
                <NodeIcon tree={tree} node={sel} look={lookOf(selState)} size={56} />
                <div>
                  <p className={`rm-state tone-${selState}`}>
                    {selState === "locked" && selStage !== undefined
                      ? tx("roadmap.tree.lockedFromLevel", { level: model.stages[selStage].levels[0] })
                      : tx(`roadmap.tree.nodeState.${selState}`)}
                  </p>
                  <h2 className="rm-node-name">{nodeName(model, sel)}</h2>
                  <p className="rm-en">
                    {nodeName(model, sel) !== sel.name && `${sel.name} · `}
                    {kindLabel(sel.kind)}
                  </p>
                </div>
              </div>
              {sel.stats.length > 0 && (
                <ul className="rm-stats">
                  {sel.stats.map((s) => (
                    <li key={s}>{statText(s)}</li>
                  ))}
                </ul>
              )}
              {note && (
                <div>
                  <p className="small muted">{note.title}</p>
                  <p className="rm-note">{note.text}</p>
                </div>
              )}
              <dl className="rm-facts">
                <div>
                  <dt>{tx("roadmap.tree.factOrder")}</dt>
                  <dd>{selTarget ? `#${selTarget.order}` : "—"}</dd>
                </div>
                <div>
                  <dt>{tx("roadmap.tree.factStage")}</dt>
                  <dd>{selStage !== undefined ? tx("roadmap.tree.factStageValue", { stage: selStage + 1 }) : "—"}</dd>
                </div>
                <div>
                  <dt>{tx("roadmap.tree.factCost")}</dt>
                  <dd>{selCost ?? "—"}</dd>
                </div>
              </dl>
            </section>
          )}

          {next ? (
            <section className="rm-callout next" aria-label={tx("roadmap.tree.nextCalloutAria")}>
              {next.node && <NodeIcon tree={tree} node={next.node} look={1} size={44} />}
              <div>
                <p className="rm-callout-kicker">{tx("roadmap.tree.nextCalloutKicker", { order: next.order })}</p>
                <p className="rm-callout-name">{nameOf(next.target)}</p>
                <p className="small">{costText(model, next)}</p>
              </div>
              {next.node && onMainTree(next.node) && (
                <button type="button" className="primary" onClick={() => show(next.target.nodeId)}>
                  {tx("app.view")}
                </button>
              )}
            </section>
          ) : (
            <section className="rm-callout next" aria-label={tx("roadmap.tree.nextCalloutAria")}>
              <p className="rm-callout-name">{noNextText(model)}</p>
            </section>
          )}

          {!model.hasTree ? (
            <section className="rm-callout" aria-label={tx("roadmap.tree.noTreeAria")}>
              <p className="rm-callout-title">{tx("roadmap.tree.noTreeTitle")}</p>
              <p className="small">{tx("roadmap.tree.noTreeBody")}</p>
              <button type="button" onClick={onOpenPipeline}>
                {tx("build.characterPaste.heading")}
              </button>
            </section>
          ) : !model.offCounted ? (
            <section className="rm-callout" aria-label={tx("roadmap.tree.offPlanAria")}>
              <p className="small">{tx("roadmap.tree.offPlanUncountedBody", { note: offUncounted() })}</p>
            </section>
          ) : model.offNodes.length > 0 ? (
            <section className="rm-callout off" aria-label={tx("roadmap.tree.offPlanAria")}>
              <p className="rm-callout-title">{tx("roadmap.tree.offPlanTitle", { count: model.off.length })}</p>
              <p className="small">
                {tx("roadmap.tree.offPlanBody", { names: offNames(model, model.offNodes, 4) })}
              </p>
              <button type="button" onClick={() => show(model.offNodes[0].id)}>
                {tx("roadmap.tree.viewOnTree")}
              </button>
            </section>
          ) : null}
        </aside>
      </div>

      <StageStrip model={model} onOpen={onOpenStage} />
    </div>
  );
}
