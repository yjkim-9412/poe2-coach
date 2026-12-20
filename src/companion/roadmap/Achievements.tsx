// 도전과제: each stage as a chapter of target nodes to collect, with the next target up front.

import { useState } from "react";
import { nameOf, stageProgressText } from "../../shared/format";
import { onMainTree, type RoadModel, type RoadTarget, type TreeData } from "../../shared/tree";
import { NodeIcon, useCountUp } from "./parts";
import { OFF_UNCOUNTED, POINTS_NOTE, costText, lookOf, noNextText, offNames, stageStateText, stageTone, statText } from "./shared";

const BADGE: Record<Exclude<RoadTarget["state"], "locked">, string> = { done: "✓ 달성", next: "● 다음 목표", plan: "예정" };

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
        <section className="rm-cheer" aria-live="polite" aria-label="단계 완료">
          <Sparkle style={{ left: 70, top: 10 }} />
          <Sparkle style={{ left: 18, bottom: 12, animationDelay: ".6s" }} />
          <Sparkle style={{ right: "30%", top: 14, animationDelay: "1.1s" }} />
          <svg aria-hidden="true" width="64" height="64" viewBox="0 0 64 64" className="rm-medal-big">
            <path d="M32 3 L57 17 L57 47 L32 61 L7 47 L7 17 Z" fill="#3A2E16" stroke="#E8B85C" strokeWidth="3" />
            <path d="M32 12 L49 22 L49 42 L32 52 L15 42 L15 22 Z" fill="#E8B85C" />
            <path d="M23 32 L29 38 L41 26" fill="none" stroke="#1A140A" strokeWidth="4" strokeLinecap="round" strokeLinejoin="round" />
          </svg>
          <div className="rm-cheer-text">
            <p className="rm-callout-kicker">단계 완료</p>
            <p className="rm-cheer-title">
              {cheer.index + 1}단계 ‘{cheer.titleKo}’ 완료!
            </p>
            <p className="small">
              목표 노드 {cheer.targets.length}개를 모두 찍었어요.
              {after
                ? ` 다음은 ${after.index + 1}단계 ‘${after.titleKo}’(레벨 ${after.levels[0]}~${after.levels[1]})이며, 목표 노드는 ${after.targets.length}개예요.`
                : " 빌드의 모든 단계를 마쳤어요."}
            </p>
          </div>
          <button type="button" onClick={closeCheer}>
            닫기
          </button>
        </section>
      )}

      <div className="rm-ach-top">
        <section className="rm-hero" aria-label="다음 목표">
          {next ? (
            <>
              {next.node && (
                <span className="rm-hero-icon">
                  <NodeIcon tree={tree} node={next.node} look={1} size={80} />
                </span>
              )}
              <div className="rm-hero-text">
                <p className="rm-callout-kicker">다음 목표 #{next.order}</p>
                <p className="rm-hero-name">{nameOf(next.target)}</p>
                {next.node?.stats[0] && <p className="rm-stat">{statText(next.node.stats[0])}</p>}
                <p className="small">{costText(model, next)}</p>
              </div>
              <div className="rm-hero-actions">
                {next.node && onMainTree(next.node) && (
                  <button type="button" className="primary" onClick={() => onShow(next.target.nodeId)}>
                    트리에서 보기
                  </button>
                )}
                <button type="button" onClick={() => onMark(next.target.nodeId, true)}>
                  직접 완료 표시
                </button>
              </div>
            </>
          ) : (
            <p className="rm-hero-name">{noNextText(model)}</p>
          )}
        </section>

        <section className="rm-points" aria-label="포인트">
          {model.hasTree ? (
            <>
              <p className="small muted">찍은 포인트 · PoB 코드 기준{model.level ? ` · 현재 레벨 ${model.level}` : ""}</p>
              <p className="rm-points-big">
                {Math.round(model.points * cu)}{" "}
                <span>
                  / 추천 {model.planPoints}
                  {model.estimated && " (추정)"}
                </span>
              </p>
              <div
                className="rm-stack"
                role="img"
                aria-label={`추천 트리 ${model.planPoints}포인트 중 추천 경로에서 찍은 ${model.onRoute}, 계획 밖 ${model.off.length}, 남은 추천 ${left}`}
              >
                <span className="in" style={{ width: `${((model.onRoute / total) * 100 * cu).toFixed(1)}%` }} />
                <span className="off" style={{ width: `${((model.off.length / total) * 100 * cu).toFixed(1)}%` }} />
              </div>
              <div className="rm-key">
                <span>
                  <i className="in" /> 추천 경로 {model.onRoute}
                </span>
                {model.offCounted && (
                  <span>
                    <i className="off" /> 계획 밖 {model.off.length}
                  </span>
                )}
                <span>
                  <i /> 남은 추천 {left}
                </span>
              </div>
              <p className="small dim">
                {POINTS_NOTE}
                {!model.offCounted && ` · ${OFF_UNCOUNTED}`} · 새로 찍은 노드는 PoB 코드를 다시 붙여 넣으면 반영돼요
              </p>
            </>
          ) : (
            <>
              <p className="small muted">목표 노드 · 직접 체크 기준</p>
              <p className="rm-points-big">
                {Math.round(model.targetsDone * cu)} <span>/ {model.targets.length}</span>
              </p>
              <p className="small dim">PoB 코드를 붙여 넣으면 찍은 노드를 하나하나 확인하고 계획 밖 노드도 찾아 줘요</p>
              <button type="button" onClick={onOpenPipeline}>
                내 캐릭터 비교하기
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
          <section key={s.index} className={`rm-chapter tone-${tone}`} aria-label={`${s.index + 1}단계 ${s.titleKo}`}>
            <div className="rm-chapter-head">
              <span className="rm-medal" aria-hidden="true">
                {s.complete ? "✓" : s.index + 1}
              </span>
              <div className="rm-chapter-title">
                <h2>
                  {s.index + 1}단계 · {s.titleKo}
                </h2>
                <p className="small muted">
                  레벨 {s.levels[0]}~{s.levels[1]} · {stageProgressText(p)}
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
                const badge = t.state === "locked" ? `레벨 ${s.levels[0]}부터` : BADGE[t.state];
                return (
                  <button
                    key={t.target.nodeId}
                    type="button"
                    className={`rm-ach state-${t.state}`}
                    disabled={!clickable}
                    onClick={() => onShow(t.target.nodeId)}
                    aria-label={`#${t.order} ${nameOf(t.target)} — ${badge}${clickable ? ", 트리에서 보기" : ""}`}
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
                        {t.taken && !t.inTree && " · 직접 체크"}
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
          직접 체크한 목표 {hand.length}개 ·{" "}
          <button type="button" className="link" onClick={() => onMark(hand[hand.length - 1], false)}>
            마지막 체크 취소
          </button>
        </p>
      )}

      {offFirst && (
        <section className="rm-callout off wide" aria-label="계획 밖 노드">
          <NodeIcon tree={tree} node={offFirst} look={2} size={56} />
          <div className="rm-hero-text">
            <p className="rm-callout-title">
              계획 밖에 찍은 노드 {model.off.length}개 —{" "}
              {offNames(model, model.offNodes, 3)}
            </p>
            <p className="small">
              도전과제에는 포함되지 않아요. 다음 리스펙 때 되돌릴 후보예요.
            </p>
          </div>
          <button type="button" onClick={() => onShow(offFirst.id)}>
            트리에서 보기
          </button>
        </section>
      )}

      <p className="rm-foot">노드 아이콘과 효과 문구: GGG 공식 패시브 트리 데이터 · 한국어 이름과 메모: 빌드 계획 파일</p>
    </div>
  );
}
