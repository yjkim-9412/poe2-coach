// Text and the stage strip the 패시브 로드맵 views share.

import { stageProgressText } from "../../shared/format";
import { nodeName, onMainTree, type RoadModel, type RoadStage, type RoadTarget, type TargetState, type TreeNode } from "../../shared/tree";
import type { NodeLook } from "./parts";

/**
 * The roadmap counts taken main-tree points, like the plan's "추천 N포인트", where 빌드 가이드 counts every pasted node:
 * this says why the two differ.
 */
export const POINTS_NOTE = "시작 노드와 전직 노드는 포인트에 포함되지 않아요";

/** Why a pasted tree shows no 계획 밖 nodes: the app counts them only against the build's own PoB paths. */
export const OFF_UNCOUNTED = "이 빌드는 단계별 PoB 경로가 없어서 계획 밖 노드를 집계하지 않아요";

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
  if (model.targetsDone === model.targets.length) return "모든 목표 노드를 찍었어요";
  if (model.level === 0) return "현재 레벨이 아직 확인되지 않았어요 · 게임에서 레벨이 오르면 다음 목표를 골라요";
  const stage = model.current === null ? null : model.stages[model.current];
  if (!stage) return `레벨 ${model.level}에 맞는 단계가 빌드에 없어요`;
  const after = model.stages[stage.index + 1];
  return `${stage.index + 1}단계에서 남은 목표가 없어요${after ? ` · 다음 목표는 레벨 ${after.levels[0]}부터` : ""}`;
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
  return list.length > max ? `${text} 등` : text;
}

/** The export marks game terms as [Term] or [Key|Shown text]; this keeps the shown text. */
export function statText(stat: string): string {
  return stat.replace(/\[(?:[^\]|]+\|)?([^\]]+)\]/g, "$1");
}

/** How far a target is, for the next-target lines. */
export function costText(model: RoadModel, t: RoadTarget): string {
  const stage = model.stages[t.stage];
  if (t.node && !onMainTree(t.node)) return "전직 노드예요 · 전직 시련에서 받은 포인트로 찍어요";
  const cost = model.cost(t.target.nodeId);
  if (t.state === "locked") return `레벨 ${stage.levels[0]}부터${cost !== null ? ` · ${cost}포인트 필요` : ""} — ${t.stage + 1}단계 목표예요`;
  if (cost === null) return model.hasTree ? "찍은 트리에서 이어지는 길을 찾지 못했어요" : "PoB 코드를 붙여 넣으면 남은 포인트를 알려 줘요";
  if (cost <= 1) return "1포인트로 바로 찍을 수 있어요";
  return `${cost}포인트 더 투자하면 도달해요`;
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
      return "✓ 완료";
    case "locked":
      return `잠김 · 레벨 ${s.levels[0]}부터`;
    case "active":
      return "진행 중";
    case "later":
      return model.current !== null && s.index < model.current ? "지난 단계" : "예정";
  }
}

export function StageStrip({ model, onOpen }: { model: RoadModel; onOpen: (index: number) => void }) {
  return (
    <section className="rm-stages" aria-label="단계 진행">
      {model.stages.map((s) => {
        const tone = stageTone(model, s);
        const pct = s.targets.length ? Math.round((s.progress.targetsDone / s.targets.length) * 100) : 0;
        return (
          <button key={s.index} type="button" className={`rm-stage tone-${tone}`} onClick={() => onOpen(s.index)}>
            <span className="rm-stage-top">
              <strong>
                {s.index + 1}단계 · {s.titleKo}
              </strong>
              <span className="rm-stage-state">{stageStateText(model, s)}</span>
            </span>
            <span className="rm-bar" aria-hidden="true">
              <span style={{ width: `${pct}%` }} />
            </span>
            <span className="small muted">
              레벨 {s.levels[0]}~{s.levels[1]} · {stageProgressText(s.progress)}
            </span>
          </button>
        );
      })}
    </section>
  );
}
