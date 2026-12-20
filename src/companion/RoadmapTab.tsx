// 패시브 로드맵: the selected build's passive tree, target nodes as achievements, gems by level, and the steps
// from build file to in-game cards. Everything here is worked out from the plan, the marks and GGG's tree export.

import { useEffect, useMemo, useState } from "react";
import { api, errorText } from "../shared/api";
import { buildModel, loadTree, type TreeData } from "../shared/tree";
import type { ProgressView } from "../shared/types";
import { sentText, StatusLine, useSelectedBuild } from "./common";
import { PassiveStatus } from "./PassiveStatus";
import { Achievements } from "./roadmap/Achievements";
import { GemsView } from "./roadmap/GemsView";
import { Pipeline, type SendResult } from "./roadmap/Pipeline";
import { POINTS_NOTE } from "./roadmap/shared";
import { TreeView, type Focus } from "./roadmap/TreeView";
import "./roadmap/roadmap.css";

const VIEWS = [
  ["tree", "트리"],
  ["ach", "도전과제"],
  ["gems", "스킬 젬"],
  ["pipe", "진행 순서"],
] as const;
type View = (typeof VIEWS)[number][0];

export function RoadmapTab({ progress, onOpenBuilds }: { progress: ProgressView | null; onOpenBuilds: () => void }) {
  const level = progress?.level ?? 0;
  const { id, builds, selected, plan, marks, roadmap, loaded, refreshMarks, markTarget, markGem } = useSelectedBuild(level);
  const [tree, setTree] = useState<TreeData | null>(null);
  const [treeError, setTreeError] = useState<string | null>(null);
  const [view, setView] = useState<View>("tree");
  const [focus, setFocus] = useState<Focus | null>(null);
  const [sent, setSent] = useState<SendResult | null>(null);

  useEffect(() => {
    loadTree().then(setTree, (e) => setTreeError(errorText(e)));
  }, []);

  const model = useMemo(
    () => (tree && plan && roadmap ? buildModel(tree, plan, marks, roadmap) : null),
    [tree, plan, marks, roadmap],
  );

  const show = (id: string) => {
    setView("tree");
    setFocus((f) => ({ id, nonce: (f?.nonce ?? 0) + 1 }));
  };
  const send = async () => {
    try {
      const guide = await api.sendToGame();
      setSent({ ok: true, text: sentText(guide), path: guide.path, copy: guide.copy });
    } catch (e) {
      setSent({ ok: false, text: errorText(e) });
    }
  };

  if (!loaded) return <p className="muted">불러오는 중…</p>;
  if (!plan) {
    return (
      <div className="panel">
        <p className="head">빌드를 먼저 골라 주세요</p>
        <p className="line">패시브 로드맵은 고른 빌드의 목표 노드와 젬 계획으로 만들어요.</p>
        <button type="button" onClick={onOpenBuilds}>
          빌드 가이드로 가기
        </button>
      </div>
    );
  }
  if (treeError) return <p className="message error">{treeError}</p>;
  if (!tree || !model) return <p className="muted">패시브 트리를 그리는 중…</p>;

  const entry = builds.find((b) => b.file === selected) ?? null;
  const buildKey = entry?.file ?? plan.plan.name;

  return (
    <div className="rm">
      <div className="rm-head">
        <div className="grow">
          <p className="kicker">
            목표 빌드 · {plan.plan.name} · 기준 패치 {plan.plan.patch}
          </p>
          <h1 className="page-title">패시브 로드맵</h1>
        </div>
        <div className="rm-points-box" aria-label="찍은 포인트" title={model.hasTree ? POINTS_NOTE : undefined}>
          {model.hasTree ? (
            <>
              <span className="small muted">{marks.passive?.imported === false ? "확인된 포인트" : "찍은 포인트"}</span>
              <strong>{model.points}</strong>
              <span className="muted">
                / 추천 {model.planPoints}
                {model.estimated && " (추정)"}
              </span>
              {model.off.length > 0 && <span className="tone-off small">· 계획 밖 {model.off.length}</span>}
            </>
          ) : (
            <>
              <span className="small muted">목표 노드</span>
              <strong>{model.targetsDone}</strong>
              <span className="muted">/ {model.targets.length}</span>
            </>
          )}
        </div>
        <button type="button" className="primary" onClick={() => void send()}>
          게임에 가이드 보내기
        </button>
      </div>
      <PassiveStatus marks={marks} />
      {view !== "pipe" && <StatusLine status={sent} />}

      <nav className="rm-tabs" aria-label="패시브 로드맵 보기">
        {VIEWS.map(([k, label]) => (
          <button key={k} type="button" aria-current={view === k ? "page" : undefined} onClick={() => setView(k)}>
            {label}
          </button>
        ))}
      </nav>

      {/* Kept while another view shows, so the tree stays where the player left it. */}
      <div hidden={view !== "tree"}>
        <TreeView
          key={buildKey}
          tree={tree}
          model={model}
          focus={focus}
          onOpenStage={() => setView("ach")}
          onOpenPipeline={() => setView("pipe")}
        />
      </div>
      {view === "ach" && (
        <Achievements
          key={buildKey}
          tree={tree}
          model={model}
          build={buildKey}
          onShow={show}
          onMark={markTarget}
          onOpenPipeline={() => setView("pipe")}
        />
      )}
      {view === "gems" && <GemsView plan={plan} marks={marks} level={level} count={roadmap?.gems ?? null} onMark={markGem} />}
      {view === "pipe" && (
        <Pipeline
          key={buildKey}
          tree={tree}
          plan={plan}
          entry={entry}
          model={model}
          marks={marks}
          progress={progress}
          sent={sent}
          onSend={() => void send()}
          onMark={markTarget}
          onChanged={() => void refreshMarks()}
          onOpenBuilds={onOpenBuilds}
          characterId={id}
        />
      )}
    </div>
  );
}
