import { tx } from "../../shared/i18n";
// 도전과제: each stage as a chapter of target nodes to collect, with the next target up front.

import { useState } from "react";
import { nameOf, stageProgressText } from "../../shared/format";
import { onMainTree, type RoadModel, type RoadTarget, type TreeData } from "../../shared/tree";
import { NodeIcon, useCountUp } from "./parts";
import { offUncounted, pointsNote, costText, lookOf, noNextText, offNames, stageStateText, stageTone, statText } from "./shared";

const badgeLabels = (): Record<Exclude<RoadTarget["state"], "locked">, string> => ({ done: tx("roadmap.achievements.badgeDone"), next: tx("roadmap.achievements.badgeNext"), plan: tx("roadmap.achievements.badgePlan") });

/** The last stage the player saw the "완료" banner for, kept per build. */
function cheerKey(build: string) {
  return `poe2coach.roadmap.cheer.${build}`;
}

function Sparkle({ style }: { style: React.CSSProperties }) {
  return (
    <svg className="rm-twinkle" aria-hidden="true" width="12" height="12" viewBox="0 0 10 10" style={style}>
      <path d="M5 0 L6 4 L10 5 L6 6 L5 10 L4 6 L0 5 L4 4 Z" fill="#FFE3A3" />
    </svg>
  );
}

export function Achievements({
  tree,
  model,
  build,
  onShow,
  onMark,
  onOpenPipeline,
}: {
  tree: TreeData;
  model: RoadModel;
  build: string;
  onShow: (id: string) => void;
  onMark: (id: string, done: boolean) => void;
  onOpenPipeline: () => void;
}) {
  const cu = useCountUp(build);
  const [seen, setSeen] = useState(() => Number(localStorage.getItem(cheerKey(build)) ?? -1));
  const lastDone = model.stages.reduce((last, s) => (s.complete ? s.index : last), -1);
  const cheer = lastDone > seen ? model.stages[lastDone] : null;
  const after = cheer ? model.stages[cheer.index + 1] : undefined;
  const closeCheer = () => {
    localStorage.setItem(cheerKey(build), String(lastDone));
    setSeen(lastDone);
  };

  const next = model.next;
  const total = Math.max(1, model.planPoints + model.off.length);
  const left = Math.max(0, model.planPoints - model.onRoute);
  const hand = model.handChecked;
  const offFirst = model.offNodes[0];

  return (
    <div className="rm-ach-page">
      {cheer && (
        <section className="rm-cheer" aria-live="polite" aria-label={tx("roadmap.achievements.cheerAria")}>
          <Sparkle style={{ left: 70, top: 10 }} />
          <Sparkle style={{ left: 18, bottom: 12, animationDelay: ".6s" }} />
          <Sparkle style={{ right: "30%", top: 14, animationDelay: "1.1s" }} />
          <svg aria-hidden="true" width="64" height="64" viewBox="0 0 64 64" className="rm-medal-big">
            <path d="M32 3 L57 17 L57 47 L32 61 L7 47 L7 17 Z" fill="#3A2E16" stroke="#E8B85C" strokeWidth="3" />
            <path d="M32 12 L49 22 L49 42 L32 52 L15 42 L15 22 Z" fill="#E8B85C" />
            <path d="M23 32 L29 38 L41 26" fill="none" stroke="#1A140A" strokeWidth="4" strokeLinecap="round" strokeLinejoin="round" />
          </svg>
          <div className="rm-cheer-text">
            <p className="rm-callout-kicker">{tx("roadmap.achievements.cheerKicker")}</p>
            <p className="rm-cheer-title">
              {tx("roadmap.achievements.cheerTitle", { stage: cheer.index + 1, title: cheer.titleKo })}
            </p>
            <p className="small">
              {tx("roadmap.achievements.cheerSummary", { count: cheer.targets.length })}
              {after
                ? " " + tx("roadmap.achievements.cheerNext", { stage: after.index + 1, title: after.titleKo, start: after.levels[0], end: after.levels[1], count: after.targets.length })
                : " " + tx("roadmap.achievements.cheerAllDone")}
            </p>
          </div>
          <button type="button" onClick={closeCheer}>
            {tx("app.close")}
          </button>
        </section>
      )}

      <div className="rm-ach-top">
        <section className="rm-hero" aria-label={tx("roadmap.achievements.nextAria")}>
          {next ? (
            <>
              {next.node && (
                <span className="rm-hero-icon">
                  <NodeIcon tree={tree} node={next.node} look={1} size={80} />
                </span>
              )}
              <div className="rm-hero-text">
                <p className="rm-callout-kicker">{tx("roadmap.tree.nextCalloutKicker", { order: next.order })}</p>
                <p className="rm-hero-name">{nameOf(next.target)}</p>
                {next.node?.stats[0] && <p className="rm-stat">{statText(next.node.stats[0])}</p>}
                <p className="small">{costText(model, next)}</p>
              </div>
              <div className="rm-hero-actions">
                {next.node && onMainTree(next.node) && (
                  <button type="button" className="primary" onClick={() => onShow(next.target.nodeId)}>
                    {tx("roadmap.tree.viewOnTree")}
                  </button>
                )}
                <button type="button" onClick={() => onMark(next.target.nodeId, true)}>
                  {tx("roadmap.achievements.markDoneManual")}
                </button>
              </div>
            </>
          ) : (
            <p className="rm-hero-name">{noNextText(model)}</p>
          )}
        </section>

        <section className="rm-points" aria-label={tx("roadmap.achievements.pointsAria")}>
          {model.hasTree ? (
            <>
              <p className="small muted">{model.level ? tx("roadmap.achievements.confirmedPointsLevel", { level: model.level }) : tx("roadmap.confirmedPoints")}</p>
              <p className="rm-points-big">
                {Math.round(model.points * cu)}{" "}
                <span>
                  {tx("roadmap.recommendedPoints", { points: model.planPoints })}
                  {model.estimated && tx("roadmap.estimatedSuffix")}
                </span>
              </p>
              <div
                className="rm-stack"
                role="img"
                aria-label={tx("roadmap.achievements.stackAria", { planPoints: model.planPoints, onRoute: model.onRoute, off: model.off.length, left })}
              >
                <span className="in" style={{ width: `${((model.onRoute / total) * 100 * cu).toFixed(1)}%` }} />
                <span className="off" style={{ width: `${((model.off.length / total) * 100 * cu).toFixed(1)}%` }} />
              </div>
              <div className="rm-key">
                <span>
                  <i className="in" /> {tx("roadmap.achievements.keyOnRoute", { count: model.onRoute })}
                </span>
                {model.offCounted && (
                  <span>
                    <i className="off" /> {tx("roadmap.achievements.keyOffPlan", { count: model.off.length })}
                  </span>
                )}
                <span>
                  <i /> {tx("roadmap.achievements.keyRemaining", { count: left })}
                </span>
              </div>
              <p className="small dim">
                {pointsNote()}
                {!model.offCounted && ` · ${offUncounted()}`} · <span>{tx("roadmap.achievements.missingNodesHint")}</span>
              </p>
            </>
          ) : (
            <>
              <p className="small muted">{tx("roadmap.achievements.manualTargetsLabel")}</p>
              <p className="rm-points-big">
                {Math.round(model.targetsDone * cu)} <span>/ {model.targets.length}</span>
              </p>
              <p className="small dim">{tx("roadmap.achievements.manualTargetsHint")}</p>
              <button type="button" onClick={onOpenPipeline}>
                {tx("build.characterPaste.heading")}
              </button>
            </>
          )}
        </section>
      </div>

      {model.stages.map((s) => {
        const tone = stageTone(model, s);
        const p = s.progress;
        const base = p.pathTotal ? p.pathTaken / p.pathTotal : p.targetsTotal ? p.targetsDone / p.targetsTotal : 0;
        return (
          <section key={s.index} className={`rm-chapter tone-${tone}`} aria-label={tx("roadmap.stageHeader", { stage: s.index + 1, title: s.titleKo })}>
            <div className="rm-chapter-head">
              <span className="rm-medal" aria-hidden="true">
                {s.complete ? "✓" : s.index + 1}
              </span>
              <div className="rm-chapter-title">
                <h2>
                  {tx("roadmap.stageHeader", { stage: s.index + 1, title: s.titleKo })}
                </h2>
                <p className="small muted">
                  {tx("roadmap.stageLevels", { start: s.levels[0], end: s.levels[1], progress: stageProgressText(p) })}
                </p>
              </div>
              <span className="rm-stage-state">{stageStateText(model, s)}</span>
            </div>
            <div className="rm-bar big" aria-hidden="true">
              <span style={{ width: `${(base * 100 * cu).toFixed(1)}%` }} />
            </div>
            <div className="rm-ach-grid">
              {s.targets.map((t) => {
                const clickable = t.node !== null && onMainTree(t.node);
                const badge = t.state === "locked" ? tx("roadmap.achievements.badgeLocked", { level: s.levels[0] }) : badgeLabels()[t.state];
                return (
                  <button
                    key={t.target.nodeId}
                    type="button"
                    className={`rm-ach state-${t.state}`}
                    disabled={!clickable}
                    onClick={() => onShow(t.target.nodeId)}
                    aria-label={tx(clickable ? "roadmap.achievements.nodeButtonAriaClickable" : "roadmap.achievements.nodeButtonAria", { order: t.order, name: nameOf(t.target), badge })}
                  >
                    {t.node && <NodeIcon tree={tree} node={t.node} look={lookOf(t.state)} size={56} />}
                    <span className="rm-ach-text">
                      <span className="small dim">
                        #{t.order} · {t.target.nameEn}
                      </span>
                      <span className="rm-ach-name">{nameOf(t.target)}</span>
                      {t.node?.stats[0] && <span className="small muted">{statText(t.node.stats[0])}</span>}
                      <span className="rm-badge">
                        {badge}
                        {t.taken && !t.inTree && " · " + tx("roadmap.achievements.badgeManual")}
                      </span>
                    </span>
                  </button>
                );
              })}
            </div>
          </section>
        );
      })}

      {hand.length > 0 && (
        <p className="small muted">
          {tx("roadmap.achievements.manualCheckedCount", { count: hand.length }) + " · "}
          <button type="button" className="link" onClick={() => onMark(hand[hand.length - 1], false)}>
            {tx("roadmap.achievements.undoLastManual")}
          </button>
        </p>
      )}

      {offFirst && (
        <section className="rm-callout off wide" aria-label={tx("roadmap.tree.offPlanAria")}>
          <NodeIcon tree={tree} node={offFirst} look={2} size={56} />
          <div className="rm-hero-text">
            <p className="rm-callout-title">
              {tx("roadmap.achievements.offPlanSummary", { count: model.off.length, names: offNames(model, model.offNodes, 3) })}

            </p>
            <p className="small">
              {tx("roadmap.achievements.offPlanNote")}
            </p>
          </div>
          <button type="button" onClick={() => onShow(offFirst.id)}>
            {tx("roadmap.tree.viewOnTree")}
          </button>
        </section>
      )}

      <p className="rm-foot">{tx("roadmap.achievements.footer")}</p>
    </div>
  );
}
