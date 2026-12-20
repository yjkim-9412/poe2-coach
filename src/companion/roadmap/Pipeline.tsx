// 진행 순서: from a build file to the cards in the game, one step at a time.

import { useState } from "react";
import { CARD_SECONDS, nameOf } from "../../shared/format";
import type { RoadModel, TreeData } from "../../shared/tree";
import type { BuildEntry, Marks, ProgressView, ResolvedPlan } from "../../shared/types";
import { StatusLine, useCharacterImport, XmlFileButton, type Status } from "../common";
import { NodeIcon } from "./parts";
import { OFF_UNCOUNTED, POINTS_NOTE, costText, noNextText } from "./shared";

type Dot = "done" | "live" | "todo";

/** On success `path` is the written file. */
export type SendResult = Status & { path?: string; copy?: boolean };

function hosts(urls: string[]): string {
  const names = urls.flatMap((u) => {
    try {
      return [new URL(u).hostname.replace(/^www\./, "")];
    } catch {
      return [];
    }
  });
  return [...new Set(names)].join(", ");
}

export function Pipeline({
  tree,
  plan,
  entry,
  model,
  marks,
  progress,
  sent,
  onSend,
  onMark,
  onChanged,
  onOpenBuilds,
  characterId,
}: {
  tree: TreeData;
  plan: ResolvedPlan;
  entry: BuildEntry | null;
  model: RoadModel;
  marks: Marks;
  progress: ProgressView | null;
  sent: SendResult | null;
  onSend: () => void;
  onMark: (id: string, done: boolean) => void;
  onChanged: () => void;
  onOpenBuilds: () => void;
  /** The character the tab was read for: a paste is kept for it only. */
  characterId: string | null;
}) {
  const [step, setStep] = useState(3);
  const [mode, setMode] = useState<"pob" | "check">(marks.character || marks.targets_done.length === 0 ? "pob" : "check");
  const paste = useCharacterImport(characterId, onChanged);

  const hand = model.handChecked.length;
  const next = model.next;
  const card = model.nextAtLevelUp;


  const steps: { title: string; status: string; dot: Dot }[] = [
    { title: "빌드 가져오기", status: plan.plan.name, dot: "done" },
    { title: "추적할 노드 선정", status: `목표 ${model.targets.length}개 · ${model.planPoints}포인트`, dot: "done" },
    {
      title: "내 캐릭터 비교하기",
      status: model.hasTree ? `내 트리 · ${model.points}포인트` : hand > 0 ? `직접 체크 ${hand}개` : "미연동",
      dot: model.hasTree || hand > 0 ? "done" : "todo",
    },
    {
      title: "레벨업 시 다음 목표 안내",
      status: progress?.logPath ? "게임 로그 연결됨" : "게임 로그 미연결",
      dot: progress?.logPath ? "live" : "todo",
    },
    { title: "게임 내 가이드 (.build)", status: sent?.ok ? "보냄" : "보내기 전", dot: sent?.ok ? "done" : "todo" },
  ];

  const issues = entry ? entry.errors.length : 0;
  const warnings = entry ? entry.warnings.length : 0;

  return (
    <div className="rm-pipe">
      <ol className="rm-steps" aria-label="진행 순서">
        {steps.map((s, i) => (
          <li key={s.title}>
            <button type="button" aria-current={step === i + 1 ? "step" : undefined} onClick={() => setStep(i + 1)}>
              <span className="rm-step-top">
                <span className={`rm-step-dot ${s.dot}`} aria-hidden="true">
                  {s.dot === "done" ? "✓" : i + 1}
                </span>
                <span className="rm-step-title">{s.title}</span>
              </span>
              <span className={`small rm-step-status ${s.dot}`}>{s.status}</span>
            </button>
            {i < steps.length - 1 && (
              <svg aria-hidden="true" width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="#6A5426" strokeWidth="3" strokeLinecap="round" strokeLinejoin="round">
                <path d="M9 5 L16 12 L9 19" />
              </svg>
            )}
          </li>
        ))}
      </ol>

      {step === 1 && (
        <section className="rm-panel" aria-label="빌드 가져오기">
          <h2>1. 빌드 가져오기</h2>
          <p className="rm-lead">
            AI 에이전트가 공략을 조사해 빌드 파일을 생성해요. 파일은 <code>%USERPROFILE%\POE2Coach\builds\</code>에 모이고, 빌드 가이드
            탭에서 하나를 골라요.
          </p>
          <div className="rm-pipe-row">
            <div className="grow">
              <p className="rm-strong">{plan.plan.name}</p>
              <p className="small muted">
                패치 {plan.plan.patch} · 전직 {plan.plan.ascendancy} · 단계 {plan.stages.length}개
                {plan.plan.sources.length > 0 && ` · 출처 ${hosts(plan.plan.sources)}`}
              </p>
            </div>
            <span className={`rm-strong ${issues ? "tone-off" : "tone-done"}`}>
              {issues ? `오류 ${issues}개` : warnings ? `✓ 선택됨 · 참고할 점 ${warnings}개` : "✓ 선택됨 · 오류 없음"}
            </span>
            <button type="button" onClick={onOpenBuilds}>
              다른 빌드 고르기
            </button>
          </div>
        </section>
      )}

      {step === 2 && (
        <section className="rm-panel" aria-label="추적할 노드 선정">
          <h2>2. 추적할 노드 선정</h2>
          <p className="rm-lead">
            단계별로 목표 노드를 순서대로 정리해요. PoB 경로가 없는 단계는 공식 트리 데이터를 바탕으로{" "}
            {model.start ? "직업 시작점에서 " : ""}이어지는 가장 짧은 경로를 계산해요(추정). 노드 이름은 빌드를 선택할 때 공식 데이터와 대조해요.
          </p>
          <div className="rm-pipe-grid">
            {model.stages.map((s) => (
              <div key={s.index} className="rm-pipe-cell">
                <p className="rm-strong">
                  {s.index + 1}단계 · {s.titleKo}
                </p>
                <p className="small muted">
                  목표 {s.targets.length}개 ·{" "}
                  {s.progress.pathTotal > 0 ? `PoB 경로 ${s.progress.pathTotal}노드` : `추정 경로 ${s.route.length}포인트`}
                </p>
              </div>
            ))}
          </div>
          <p className="rm-good">
            목표 노드 {model.targets.length}개 · 추천 트리 합계 {model.planPoints}포인트{model.estimated && " (추정 포함)"}
          </p>
        </section>
      )}

      {step === 3 && (
        <section className="rm-panel accent" aria-label="내 캐릭터 비교하기">
          <h2>3. 내 캐릭터 비교하기</h2>
          <div className="rm-seg" role="group" aria-label="비교 방법">
            <button type="button" aria-pressed={mode === "pob"} onClick={() => setMode("pob")}>
              PoB 코드 붙여넣기
            </button>
            <button type="button" aria-pressed={mode === "check"} onClick={() => setMode("check")}>
              직접 체크
            </button>
          </div>
          {mode === "pob" ? (
            <div className="rm-pipe-row top">
              <div className="rm-pob">
                <label htmlFor="rm-pob" className="small muted">
                  pob.co.kr, Path of Building, Solved Exile에서 내 캐릭터를 내보낸 코드나 XML
                </label>
                <textarea id="rm-pob" rows={4} value={paste.code} onChange={(e) => paste.setCode(e.target.value)} spellCheck={false} />
                <div className="rm-pipe-row">
                  <button type="button" className="primary" disabled={!paste.code.trim()} onClick={() => void paste.importCode()}>
                    비교하기
                  </button>
                  <XmlFileButton onText={paste.setCode} />
                  <span className="small dim">코드는 내 PC에서만 처리되며 AI로 전송하지 않아요</span>
                </div>
                <StatusLine status={paste.result} />
              </div>
              {marks.character ? (
                <div className="rm-pob-result">
                  <p className="small muted">
                    내 트리{marks.character.level ? ` · 코드 기준 레벨 ${marks.character.level}` : ""}
                  </p>
                  <div className="rm-figures">
                    <div>
                      <span>찍은 포인트</span>
                      <strong>{model.points}</strong>
                    </div>
                    <div>
                      <span>추천 경로</span>
                      <strong className="tone-done">{model.onRoute}</strong>
                    </div>
                    <div>
                      <span>계획 밖</span>
                      <strong className="tone-off">{model.offCounted ? model.off.length : "—"}</strong>
                    </div>
                    <div>
                      <span>알 수 없는 노드</span>
                      <strong>{marks.character.unknown}</strong>
                    </div>
                  </div>
                  <p className="small dim">
                    {POINTS_NOTE}
                    {!model.offCounted && ` · ${OFF_UNCOUNTED}`}
                  </p>
                  <p className="small">
                    목표 노드 {model.targetsDone}개 달성
                    {next && ` → 다음 목표 #${next.order} ${nameOf(next.target)}`}
                  </p>
                  <button type="button" className="link" onClick={() => void paste.clearTree()}>
                    비교 트리 초기화
                  </button>
                </div>
              ) : (
                <div className="rm-pob-result">
                  <p className="small muted">아직 붙여 넣은 트리가 없어요. 붙여 넣으면 찍은 노드와 계획 안·밖 노드를 정리해 줘요.</p>
                </div>
              )}
            </div>
          ) : (
            <div className="rm-checks">
              <p className="small muted">목표 노드를 직접 체크할 수 있어요. 로그나 PoB에서 확인한 노드는 체크를 풀 수 없어요.</p>
              {model.stages.map((s) => (
                <div key={s.index}>
                  <p className="rm-strong">
                    {s.index + 1}단계 · {s.titleKo}
                  </p>
                  <div className="rm-check-grid">
                    {s.targets.map((t) => (
                      <label key={t.target.nodeId} className="rm-check">
                        <input type="checkbox" checked={t.taken} disabled={t.inTree} onChange={(e) => onMark(t.target.nodeId, e.target.checked)} />
                        <span className="dim">#{t.order}</span> {nameOf(t.target)}
                      </label>
                    ))}
                  </div>
                </div>
              ))}
            </div>
          )}
        </section>
      )}

      {step === 4 && (
        <section className="rm-panel" aria-label="레벨업 시 다음 목표 안내">
          <div className="rm-pipe-row top">
            <div className="grow">
              <h2>4. 레벨업 시 다음 목표 안내</h2>
              <p className="rm-lead">
                게임 로그에서 레벨업이 확인되면 게임 화면 구석에 다음 목표 노드와 새 젬을 {CARD_SECONDS}초 동안 띄워요. 찍은 목표는 건너뛰어요.
              </p>
              <p className={`small ${progress?.logPath ? "tone-live" : "tone-off"}`}>
                {progress?.logPath ? "게임 로그 연결됨 · 레벨업을 기다리는 중" : "게임 로그 미연결 — 설정에서 로그 경로를 확인해 주세요"}
              </p>
              <p className="small dim">게임 로그 파일만 읽어요 · 화면 캡처, 메모리 읽기, 자동 입력 없음</p>
            </div>
            <div className="rm-preview" aria-label="레벨업 카드 미리 보기">
              <p className="small muted">
                <strong className="tone-accent">AI 코치</strong> · 레벨업 미리 보기
              </p>
              {card ? (
                <div className="rm-preview-row">
                  {card.node && <NodeIcon tree={tree} node={card.node} look={1} size={48} />}
                  <div>
                    <p className="rm-strong">
                      레벨 {model.level + 1} — 다음 목표 #{card.order} {nameOf(card.target)}
                    </p>
                    <p className="small muted">{costText(model, card)}</p>
                  </div>
                </div>
              ) : (
                <p className="rm-strong">{model.level > 0 && next ? "다음 레벨업 카드에는 목표 노드가 없어요" : noNextText(model)}</p>
              )}
            </div>
          </div>
        </section>
      )}

      {step === 5 && (
        <section className="rm-panel" aria-label="게임 내 가이드">
          <h2>5. 게임 내 가이드 (.build)</h2>
          <p className="rm-lead">
            게임의 Build Planner 폴더에 선택한 빌드의 가이드 파일을 생성해요. 게임에서 Build Planner를 열고 이 가이드를 고르면 돼요.
          </p>
          {/* The file name is the app's to make (Windows-safe), so it shows once the guide is written. */}
          <code className="rm-path">{sent?.ok ? sent.path : "문서\\My Games\\Path of Exile 2\\BuildPlanner\\"}</code>
          <div className="rm-pipe-row">
            <button type="button" className="primary" onClick={onSend}>
              {sent?.ok ? "다시 보내기" : "게임에 보내기"}
            </button>
            {sent && !sent.ok && (
              <span className="message error" role="status">
                {sent.text}
              </span>
            )}
            {sent?.ok && <span className="small muted">{sent.copy ? "기존 파일을 보존하고 별도 가이드로 보냈어요." : "보냈어요"}</span>}
          </div>
        </section>
      )}
    </div>
  );
}
