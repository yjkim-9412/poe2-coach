// 트리: the real passive tree with the recommended tree and the player's tree, a compare slider, order numbers.

import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { keepApart, kindLabel, nodeName, onMainTree, searchNodes, type RoadModel, type TargetState, type TreeData, type TreeNode } from "../../shared/tree";
import { nameOf } from "../../shared/format";
import { NodeIcon } from "./parts";
import { nodeAt, TreeCanvas, ZOOM_MAX, ZOOM_MIN, type Camera, type TreeMode } from "./TreeCanvas";
import { OFF_UNCOUNTED, StageStrip, costText, lookOf, noNextText, offNames, statText, type NodeState } from "./shared";

const MODES: [TreeMode, string][] = [
  ["cmp", "비교"],
  ["all", "겹쳐 보기"],
  ["mine", "내 트리"],
  ["plan", "추천 트리"],
];

/** The step number's pill, with a little room around it (.rm-num). */
const BADGE_W = 34;
const BADGE_H = 24;

/** Zoom that shows node icons comfortably. */
const FOCUS_ZOOM = 0.17;

type MarkState = TargetState | "off";

const STATE_LABEL: Record<NodeState, string> = {
  done: "찍음",
  next: "다음 목표",
  plan: "빌드 추천 · 아직 안 찍음",
  locked: "빌드 추천 · 레벨 달성 후",
  off: "계획 밖 · 내가 찍음",
  route: "추천 경로 · 아직 안 찍음",
  routeDone: "추천 경로 · 찍음",
  taken: "내가 찍음 · 추천 경로 밖",
  none: "추천 트리 밖",
};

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
  const hits = useMemo(() => searchNodes(tree, model, q), [tree, model, q]);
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
    ? { title: "빌드 메모", text: selTarget.target.noteKo }
    : selState === "off"
      ? { title: "코치 메모", text: "빌드 계획에 없는 노드예요. 다음 리스펙 때 되돌릴 후보예요." }
      : selState === "route"
        ? { title: "코치 메모", text: "목표 노드로 가는 길에 있는 노드예요." }
        : null;

  const next = model.next;
  const nextCost = next ? model.cost(next.target.nodeId) : null;

  return (
    <div className="rm-tree">
      <div className="rm-tree-row">
        <section className="rm-tree-main" aria-label="패시브 트리">
          <div className="rm-toolbar">
            <div className="rm-seg" role="group" aria-label="보기">
              {MODES.map(([k, label]) => (
                <button key={k} type="button" aria-pressed={mode === k} onClick={() => setMode(k)}>
                  {label}
                </button>
              ))}
            </div>
            <div className="rm-search">
              <label htmlFor="rm-node-q" className="visually-hidden">
                노드 검색
              </label>
              <input
                id="rm-node-q"
                type="search"
                placeholder="목표 이름이나 영어로 검색"
                value={q}
                onChange={(e) => setQ(e.target.value)}
                onKeyDown={(e) => {
                  if (e.key === "Enter" && hits[0]) show(hits[0].node.id);
                  if (e.key === "Escape") setQ("");
                }}
              />
              {q.trim() !== "" && hits.length === 0 && (
                <div className="rm-hits">
                  <p className="small muted rm-nohit">찾는 노드가 없어요 · 목표가 아닌 노드는 영어 이름으로 찾아요</p>
                </div>
              )}
              {hits.length > 0 && (
                <div className="rm-hits">
                  {hits.map((h) => (
                    <button key={h.node.id} type="button" onClick={() => show(h.node.id)}>
                      {h.order !== null && `#${h.order} `}
                      {h.label}
                      {h.label !== h.node.name && <span className="rm-en"> {h.node.name}</span>}
                      {h.count > 1 && <span className="rm-en"> · {h.count}곳</span>}
                    </button>
                  ))}
                </div>
              )}
            </div>
            <div className="rm-zoom">
              <button type="button" aria-label="축소" onClick={() => zoomBy(0.8)}>
                −
              </button>
              <button type="button" aria-label="확대" onClick={() => zoomBy(1.25)}>
                +
              </button>
              <button type="button" onClick={fit}>
                전체
              </button>
              {next?.node && onMainTree(next.node) && (
                <button type="button" className="rm-go" onClick={() => show(next.target.nodeId)}>
                  다음 목표로
                </button>
              )}
            </div>
          </div>

          <div
            ref={viewport}
            className="rm-viewport"
            tabIndex={0}
            aria-label="패시브 트리 — 끌어서 이동, 화살표 키로 이동, +와 −로 확대"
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
                label={`패시브 트리 — 찍은 ${model.points}포인트, 추천 트리 ${model.planPoints}포인트`}
              />
            )}

            {marks.map((m) => (
              <button
                key={`${m.state}-${m.node.id}`}
                type="button"
                className={`rm-mark look-${m.look}${m.node.id === selected ? " selected" : ""}`}
                style={{ left: m.l - 22, top: m.t - 22 }}
                aria-label={`${nodeName(model, m.node)} — ${STATE_LABEL[m.state]}`}
                onClick={() => {
                  if (!moved.current) setSelected(m.node.id);
                }}
              >
                {m.state === "next" && mode !== "mine" && (
                  <>
                    <span className="rm-pulse" aria-hidden="true" />
                    <span className="rm-next-tag" aria-hidden="true">
                      다음 목표{nextCost !== null ? ` · ${nextCost}포인트` : ""}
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
                  ← 내 트리 · 찍은 {model.points}
                </span>
                <span className="rm-side plan" style={{ left: `calc(${split}% + 12px)` }}>
                  추천 트리 · {model.planPoints} →
                </span>
                <button
                  type="button"
                  data-split="1"
                  className="rm-split-knob"
                  style={{ left: `${split}%` }}
                  aria-label="비교 슬라이더 — 왼쪽은 내 트리, 오른쪽은 추천 트리. 화살표 키로 옮겨요"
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
                찍음
              </span>
              <span>
                <i className="ring plan" />
                빌드 추천
              </span>
              <span>
                <i className="num">{next?.order ?? "#"}</i>
                다음 목표
              </span>
              <span>
                <i className="ring off" />
                계획 밖
              </span>
              <span className="hint">{cmp ? "가운데 슬라이더를 드래그해 비교 · 빈 화면을 드래그해 이동 · 휠로 확대/축소" : "숫자는 찍는 순서 · 겹치는 숫자는 확대하면 보여요 · 드래그해 이동 · 휠로 확대/축소"}</span>
            </div>
          </div>
          <p className="rm-foot">
            트리 이미지와 노드 아이콘, 효과 설명은 GGG 공식 패시브 트리 데이터(커밋 {tree.commit.slice(0, 7)})를 바탕으로 표시해요
            {model.estimated && " · PoB 경로가 없는 단계는 가장 짧은 길로 계산한 추정 경로예요"}
          </p>
        </section>

        <aside className="rm-aside">
          {sel && (
            <section className="rm-card" aria-label="선택한 노드">
              <div className="rm-node-head">
                <NodeIcon tree={tree} node={sel} look={lookOf(selState)} size={56} />
                <div>
                  <p className={`rm-state tone-${selState}`}>
                    {selState === "locked" && selStage !== undefined
                      ? `빌드 추천 · 레벨 ${model.stages[selStage].levels[0]}부터`
                      : STATE_LABEL[selState]}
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
                  <dt>순서</dt>
                  <dd>{selTarget ? `#${selTarget.order}` : "—"}</dd>
                </div>
                <div>
                  <dt>단계</dt>
                  <dd>{selStage !== undefined ? `${selStage + 1}단계` : "—"}</dd>
                </div>
                <div>
                  <dt>더 필요한 포인트</dt>
                  <dd>{selCost ?? "—"}</dd>
                </div>
              </dl>
            </section>
          )}

          {next ? (
            <section className="rm-callout next" aria-label="다음 목표">
              {next.node && <NodeIcon tree={tree} node={next.node} look={1} size={44} />}
              <div>
                <p className="rm-callout-kicker">다음 목표 #{next.order}</p>
                <p className="rm-callout-name">{nameOf(next.target)}</p>
                <p className="small">{costText(model, next)}</p>
              </div>
              {next.node && onMainTree(next.node) && (
                <button type="button" className="primary" onClick={() => show(next.target.nodeId)}>
                  보기
                </button>
              )}
            </section>
          ) : (
            <section className="rm-callout next" aria-label="다음 목표">
              <p className="rm-callout-name">{noNextText(model)}</p>
            </section>
          )}

          {!model.hasTree ? (
            <section className="rm-callout" aria-label="내 트리">
              <p className="rm-callout-title">등록된 내 트리가 없어요</p>
              <p className="small">PoB 코드를 붙여 넣으면 찍은 노드가 금색으로 보여요. 빌드에 단계별 PoB 경로가 있으면 계획 밖 노드는 빨간색이에요.</p>
              <button type="button" onClick={onOpenPipeline}>
                내 캐릭터 비교하기
              </button>
            </section>
          ) : !model.offCounted ? (
            <section className="rm-callout" aria-label="계획 밖 노드">
              <p className="small">{OFF_UNCOUNTED}. 금색은 내가 찍은 노드, 파란색은 목표까지 가는 추정 경로예요.</p>
            </section>
          ) : model.offNodes.length > 0 ? (
            <section className="rm-callout off" aria-label="계획 밖 노드">
              <p className="rm-callout-title">계획 밖에 찍은 노드 {model.off.length}개</p>
              <p className="small">
                {offNames(model, model.offNodes, 4)}. 도전과제에는 포함되지 않아요. 다음 리스펙 때 되돌릴 후보예요.
              </p>
              <button type="button" onClick={() => show(model.offNodes[0].id)}>
                트리에서 보기
              </button>
            </section>
          ) : null}
        </aside>
      </div>

      <StageStrip model={model} onOpen={onOpenStage} />
    </div>
  );
}
