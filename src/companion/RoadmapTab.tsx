import { tx } from "../shared/i18n";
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
import { pointsNote } from "./roadmap/shared";
import { TreeView, type Focus } from "./roadmap/TreeView";
import "./roadmap/roadmap.css";

const viewOptions = () => [
  ["tree", tx("roadmap.views.tree")],
  ["ach", tx("roadmap.views.ach")],
  ["gems", tx("roadmap.views.gems")],
  ["pipe", tx("roadmap.views.pipe")],
] as const;
type View = (ReturnType<typeof viewOptions>)[number][0];

export function RoadmapTab({ progress, onOpenBuilds }: { progress: ProgressView | null; onOpenBuilds: () => void }) {
  const level = progress?.level ?? 0;
  const { id, builds, selected, plan, marks, roadmap, loaded, refreshMarks, markTarget, markGem, markSupport } = useSelectedBuild(level);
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

  if (!loaded) return <p className="muted">{tx("app.loading")}</p>;
  if (!plan) {
    return (
      <div className="panel">
        <p className="head">{tx("roadmap.noBuildTitle")}</p>
        <p className="line">{tx("roadmap.noBuildBody")}</p>
        <button type="button" onClick={onOpenBuilds}>
          {tx("roadmap.goToBuilds")}
        </button>
      </div>
    );
  }
  if (treeError) return <p className="message error">{treeError}</p>;
  if (!tree || !model) return <p className="muted">{tx("roadmap.drawingTree")}</p>;

  const entry = builds.find((b) => b.file === selected) ?? null;
  const buildKey = entry?.file ?? plan.plan.name;

  return (
    <div className="rm">
      <div className="rm-head">
        <div className="grow">
          <p className="kicker">
            {tx("roadmap.kicker", { name: plan.plan.name, patch: plan.plan.patch })}
          </p>
          <h1 className="page-title">{tx("roadmap.title")}</h1>
        </div>
        <div className="rm-points-box" aria-label={tx("roadmap.pointsBoxAria")} title={model.hasTree ? pointsNote() : undefined}>
          {model.hasTree ? (
            <>
              <span className="small muted">{marks.passive?.imported === false ? tx("roadmap.confirmedPoints") : tx("roadmap.allocatedPoints")}</span>
              <strong>{model.points}</strong>
              <span className="muted">
                {tx("roadmap.recommendedPoints", { points: model.planPoints })}
                {model.estimated && tx("roadmap.estimatedSuffix")}
              </span>
              {model.off.length > 0 && <span className="tone-off small">· <span>{tx("roadmap.offPlanCount", { count: model.off.length })}</span></span>}
            </>
          ) : (
            <>
              <span className="small muted">{tx("roadmap.targetNodesLabel")}</span>
              <strong>{model.targetsDone}</strong>
              <span className="muted">/ {model.targets.length}</span>
            </>
          )}
        </div>
        <button type="button" className="primary" onClick={() => void send()}>
          {tx("build.sendToGame")}
        </button>
      </div>
      <PassiveStatus marks={marks} />
      {view !== "pipe" && <StatusLine status={sent} />}

      <nav className="rm-tabs" aria-label={tx("roadmap.viewsAriaLabel")}>
        {viewOptions().map(([k, label]) => (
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
      {view === "gems" && <GemsView key={buildKey} plan={plan} roadmap={roadmap} onMark={markGem} onSupport={markSupport} />}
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
