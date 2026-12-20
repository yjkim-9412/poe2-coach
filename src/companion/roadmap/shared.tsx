import { tx } from "../../shared/i18n";
// Text and the stage strip the 패시브 로드맵 views share.

import { stageProgressText } from "../../shared/format";
import { nodeName, onMainTree, type RoadModel, type RoadStage, type RoadTarget, type TargetState, type TreeNode } from "../../shared/tree";
import type { NodeLook } from "./parts";

/**
 * The roadmap counts taken main-tree points, like the plan's "추천 N포인트", where 빌드 가이드 counts every pasted node:
 * this says why the two differ.
 */
export const pointsNote = () => tx("roadmap.pointsNote");

/** Why a pasted tree shows no 계획 밖 nodes: the app counts them only against the build's own PoB paths. */
export const offUncounted = () => tx("roadmap.offUncounted");

/** Where a node stands: a target's state, or a node off the targets against the route and the player's tree. */
export type NodeState = TargetState | "off" | "route" | "routeDone" | "taken" | "none";

/** Taken nodes are drawn lit (2), nodes still to take plain (1), the rest dim (0). */
export function lookOf(state: NodeState): NodeLook {
  if (state === "done" || state === "routeDone" || state === "off" || state === "taken") return 2;
  if (state === "next" || state === "plan" || state === "route") return 1;
  return 0;
}

/** What to say when the level-up card's rule names no next target. */
export function noNextText(model: RoadModel): string {
  if (model.targetsDone === model.targets.length) return tx("roadmap.noNext.allDone");
  if (model.level === 0) return tx("roadmap.noNext.levelUnknown");
  const stage = model.current === null ? null : model.stages[model.current];
  if (!stage) return tx("roadmap.noNext.noStage", { level: model.level });
  const after = model.stages[stage.index + 1];
  return tx(after ? "roadmap.noNext.stageDoneNext" : "roadmap.noNext.stageDone", { stage: stage.index + 1, level: after?.levels[0] });
}

/** Names of off-plan nodes, notables first, one entry per name ("Attack Damage ×2"), with "등" past `max`. */
export function offNames(model: RoadModel, nodes: TreeNode[], max: number): string {
  const counts = new Map<string, { n: number; small: boolean }>();
  for (const node of nodes) {
    const name = nodeName(model, node);
    const c = counts.get(name) ?? { n: 0, small: node.kind === "small" };
    counts.set(name, { n: c.n + 1, small: c.small && node.kind === "small" });
  }
  const list = [...counts].sort((a, b) => Number(a[1].small) - Number(b[1].small) || b[1].n - a[1].n);
  const text = list
    .slice(0, max)
    .map(([name, c]) => (c.n > 1 ? `${name} ×${c.n}` : name))
    .join(" · ");
  return list.length > max ? tx("roadmap.offNamesMore", { names: text }) : text;
}

/** The export marks game terms as [Term] or [Key|Shown text]; this keeps the shown text. */
export function statText(stat: string): string {
  return stat.replace(/\[(?:[^\]|]+\|)?([^\]]+)\]/g, "$1");
}

/** How far a target is, for the next-target lines. */
export function costText(model: RoadModel, t: RoadTarget): string {
  const stage = model.stages[t.stage];
  if (t.node && !onMainTree(t.node)) return tx("roadmap.cost.ascendancy");
  const cost = model.cost(t.target.nodeId);
  if (t.state === "locked") return tx(cost !== null ? "roadmap.cost.lockedWithCost" : "roadmap.cost.locked", { level: stage.levels[0], cost, stage: t.stage + 1 });
  if (cost === null) return model.hasTree ? tx("roadmap.cost.unreachable") : tx("roadmap.cost.needPob");
  if (cost <= 1) return tx("roadmap.cost.onePoint");
  return tx("roadmap.cost.morePoints", { cost });
}

export type StageTone = "complete" | "active" | "locked" | "later";

export function stageTone(model: RoadModel, s: RoadStage): StageTone {
  if (s.complete) return "complete";
  if (s.locked) return "locked";
  return model.current === s.index ? "active" : "later";
}

export function stageStateText(model: RoadModel, s: RoadStage): string {
  switch (stageTone(model, s)) {
    case "complete":
      return tx("roadmap.stageState.complete");
    case "locked":
      return tx("roadmap.stageState.locked", { level: s.levels[0] });
    case "active":
      return tx("roadmap.stageState.active");
    case "later":
      return model.current !== null && s.index < model.current ? tx("roadmap.stageState.past") : tx("roadmap.stageState.upcoming");
  }
}

export function StageStrip({ model, onOpen }: { model: RoadModel; onOpen: (index: number) => void }) {
  return (
    <section className="rm-stages" aria-label={tx("roadmap.stageStripAria")}>
      {model.stages.map((s) => {
        const tone = stageTone(model, s);
        const pct = s.targets.length ? Math.round((s.progress.targetsDone / s.targets.length) * 100) : 0;
        return (
          <button key={s.index} type="button" className={`rm-stage tone-${tone}`} onClick={() => onOpen(s.index)}>
            <span className="rm-stage-top">
              <strong>
                {tx("roadmap.stageHeader", { stage: s.index + 1, title: s.titleKo })}
              </strong>
              <span className="rm-stage-state">{stageStateText(model, s)}</span>
            </span>
            <span className="rm-bar" aria-hidden="true">
              <span style={{ width: `${pct}%` }} />
            </span>
            <span className="small muted">
              {tx("roadmap.stageLevels", { start: s.levels[0], end: s.levels[1], progress: stageProgressText(s.progress) })}
            </span>
          </button>
        );
      })}
    </section>
  );
}
