import { tx } from "../../shared/i18n";
// 진행 순서: from a build file to the cards in the game, one step at a time.

import { useState } from "react";
import { CARD_SECONDS, nameOf } from "../../shared/format";
import type { RoadModel, TreeData } from "../../shared/tree";
import type { BuildEntry, Marks, ProgressView, ResolvedPlan } from "../../shared/types";
import { StatusLine, useCharacterImport, XmlFileButton, type Status } from "../common";
import { NodeIcon } from "./parts";
import { offUncounted, pointsNote, costText, noNextText } from "./shared";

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
    { title: tx("roadmap.pipeline.step1.title"), status: plan.plan.name, dot: "done" },
    { title: tx("roadmap.pipeline.step2.title"), status: tx("roadmap.pipeline.step2.status", { targets: model.targets.length, points: model.planPoints }), dot: "done" },
    {
      title: tx("roadmap.pipeline.step3.title"),
      status: model.hasTree ? tx("roadmap.pipeline.step3.statusTree", { points: model.points }) : hand > 0 ? tx("roadmap.pipeline.step3.statusManual", { count: hand }) : tx("roadmap.pipeline.step3.statusNone"),
      dot: model.hasTree || hand > 0 ? "done" : "todo",
    },
    {
      title: tx("roadmap.pipeline.step4.title"),
      status: progress?.logPath ? tx("app.chips.logConnected") : tx("app.chips.logDisconnected"),
      dot: progress?.logPath ? "live" : "todo",
    },
    { title: tx("roadmap.pipeline.step5.title"), status: sent?.ok ? tx("roadmap.pipeline.step5.statusSent") : tx("roadmap.pipeline.step5.statusUnsent"), dot: sent?.ok ? "done" : "todo" },
  ];

  const issues = entry ? entry.errors.length : 0;
  const warnings = entry ? entry.warnings.length : 0;

  return (
    <div className="rm-pipe">
      <ol className="rm-steps" aria-label={tx("roadmap.pipeline.stepsAria")}>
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
        <section className="rm-panel" aria-label={tx("roadmap.pipeline.step1.title")}>
          <h2>{tx("roadmap.pipeline.step1.heading")}</h2>
          <p className="rm-lead">
            {tx("roadmap.pipeline.step1.lead", { path: "%USERPROFILE%\\POE2Coach\\builds\\" })}

          </p>
          <div className="rm-pipe-row">
            <div className="grow">
              <p className="rm-strong">{plan.plan.name}</p>
              <p className="small muted">
                {tx("roadmap.pipeline.step1.meta", { patch: plan.plan.patch, ascendancy: plan.plan.ascendancy, count: plan.stages.length })}
                {plan.plan.sources.length > 0 && " · " + tx("roadmap.pipeline.step1.sources", { hosts: hosts(plan.plan.sources) })}
              </p>
            </div>
            <span className={`rm-strong ${issues ? "tone-off" : "tone-done"}`}>
              {issues ? tx("roadmap.pipeline.step1.statusErrors", { count: issues }) : warnings ? tx("roadmap.pipeline.step1.statusWarnings", { count: warnings }) : tx("roadmap.pipeline.step1.statusOk")}
            </span>
            <button type="button" onClick={onOpenBuilds}>
              {tx("roadmap.pipeline.step1.pickOther")}
            </button>
          </div>
        </section>
      )}

      {step === 2 && (
        <section className="rm-panel" aria-label={tx("roadmap.pipeline.step2.title")}>
          <h2>{tx("roadmap.pipeline.step2.heading")}</h2>
          <p className="rm-lead">
            {tx(model.start ? "roadmap.pipeline.step2.leadWithStart" : "roadmap.pipeline.step2.leadNoStart")}

          </p>
          <div className="rm-pipe-grid">
            {model.stages.map((s) => (
              <div key={s.index} className="rm-pipe-cell">
                <p className="rm-strong">
                  {tx("roadmap.stageHeader", { stage: s.index + 1, title: s.titleKo })}
                </p>
                <p className="small muted">
                  {s.progress.pathTotal > 0 ? tx("roadmap.pipeline.step2.cellPob", { targets: s.targets.length, nodes: s.progress.pathTotal })
                  : tx("roadmap.pipeline.step2.cellEst", { targets: s.targets.length, points: s.route.length })}
                </p>
              </div>
            ))}
          </div>
          <p className="rm-good">
            {tx("roadmap.pipeline.step2.total", { targets: model.targets.length, points: model.planPoints })}
            {model.estimated && tx("roadmap.pipeline.step2.totalEstimated")}
          </p>
        </section>
      )}

      {step === 3 && (
        <section className="rm-panel accent" aria-label={tx("roadmap.pipeline.step3.title")}>
          <h2>{tx("roadmap.pipeline.step3.heading")}</h2>
          <div className="rm-seg" role="group" aria-label={tx("roadmap.pipeline.step3.modeAria")}>
            <button type="button" aria-pressed={mode === "pob"} onClick={() => setMode("pob")}>
              {tx("roadmap.pipeline.step3.modePob")}
            </button>
            <button type="button" aria-pressed={mode === "check"} onClick={() => setMode("check")}>
              {tx("roadmap.pipeline.step3.modeCheck")}
            </button>
          </div>
          {mode === "pob" ? (
            <div className="rm-pipe-row top">
              <div className="rm-pob">
                <label htmlFor="rm-pob" className="small muted">
                  {tx("roadmap.pipeline.step3.pobLabel")}
                </label>
                <textarea id="rm-pob" rows={4} value={paste.code} onChange={(e) => paste.setCode(e.target.value)} spellCheck={false} />
                <div className="rm-pipe-row">
                  <button type="button" className="primary" disabled={!paste.code.trim()} onClick={() => void paste.importCode()}>
                    {tx("build.characterPaste.compareButton")}
                  </button>
                  <XmlFileButton onText={paste.setCode} />
                  <span className="small dim">{tx("roadmap.pipeline.step3.privacyHint")}</span>
                </div>
                <StatusLine status={paste.result} />
              </div>
              {marks.character ? (
                <div className="rm-pob-result">
                  <p className="small muted">
                    {marks.character.level ? tx("roadmap.pipeline.step3.myTreeLevel", { level: marks.character.level }) : tx("roadmap.pipeline.step3.myTreeHead")}
                  </p>
                  <div className="rm-figures">
                    <div>
                      <span>{tx("roadmap.pipeline.step3.figAllocated")}</span>
                      <strong>{model.points}</strong>
                    </div>
                    <div>
                      <span>{tx("roadmap.pipeline.step3.figOnRoute")}</span>
                      <strong className="tone-done">{model.onRoute}</strong>
                    </div>
                    <div>
                      <span>{tx("roadmap.pipeline.step3.figOffPlan")}</span>
                      <strong className="tone-off">{model.offCounted ? model.off.length : "—"}</strong>
                    </div>
                    <div>
                      <span>{tx("roadmap.pipeline.step3.figUnknown")}</span>
                      <strong>{marks.character.unknown}</strong>
                    </div>
                  </div>
                  <p className="small dim">
                    {pointsNote()}
                    {!model.offCounted && ` · ${offUncounted()}`}
                  </p>
                  <p className="small">
                    {tx("roadmap.pipeline.step3.targetsReached", { done: model.targetsDone })}
                    {next && tx("roadmap.pipeline.step3.nextArrow", { order: next.order, name: nameOf(next.target) })}
                  </p>
                  <button type="button" className="link" onClick={() => void paste.clearTree()}>
                    {tx("build.characterPaste.resetTree")}
                  </button>
                </div>
              ) : (
                <div className="rm-pob-result">
                  <p className="small muted">{tx("roadmap.pipeline.step3.emptyResult")}</p>
                </div>
              )}
            </div>
          ) : (
            <div className="rm-checks">
              <p className="small muted">{tx("roadmap.pipeline.step3.manualHint")}</p>
              {model.stages.map((s) => (
                <div key={s.index}>
                  <p className="rm-strong">
                    {tx("roadmap.stageHeader", { stage: s.index + 1, title: s.titleKo })}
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
        <section className="rm-panel" aria-label={tx("roadmap.pipeline.step4.title")}>
          <div className="rm-pipe-row top">
            <div className="grow">
              <h2>{tx("roadmap.pipeline.step4.heading")}</h2>
              <p className="rm-lead">
                {tx("roadmap.pipeline.step4.lead", { seconds: CARD_SECONDS })}
              </p>
              <p className={`small ${progress?.logPath ? "tone-live" : "tone-off"}`}>
                {progress?.logPath ? tx("roadmap.pipeline.step4.logReady") : tx("roadmap.pipeline.step4.logMissing")}
              </p>
              <p className="small dim">{tx("roadmap.pipeline.step4.safetyNote")}</p>
            </div>
            <div className="rm-preview" aria-label={tx("roadmap.pipeline.step4.previewAria")}>
              <p className="small muted">
                <strong className="tone-accent">{tx("app.coachName")}</strong> · <span>{tx("roadmap.pipeline.step4.previewHeader")}</span>
              </p>
              {card ? (
                <div className="rm-preview-row">
                  {card.node && <NodeIcon tree={tree} node={card.node} look={1} size={48} />}
                  <div>
                    <p className="rm-strong">
                      {tx("roadmap.pipeline.step4.previewLine", { level: model.level + 1, order: card.order, name: nameOf(card.target) })}
                    </p>
                    <p className="small muted">{costText(model, card)}</p>
                  </div>
                </div>
              ) : (
                <p className="rm-strong">{model.level > 0 && next ? tx("roadmap.pipeline.step4.previewNoTarget") : noNextText(model)}</p>
              )}
            </div>
          </div>
        </section>
      )}

      {step === 5 && (
        <section className="rm-panel" aria-label={tx("roadmap.pipeline.step5.title")}>
          <h2>{tx("roadmap.pipeline.step5.heading")}</h2>
          <p className="rm-lead">
            {tx("roadmap.pipeline.step5.lead")}
          </p>
          {/* The file name is the app's to make (Windows-safe), so it shows once the guide is written. */}
          <code className="rm-path">{sent?.ok ? sent.path : tx("roadmap.pipeline.step5.defaultPath")}</code>
          <div className="rm-pipe-row">
            <button type="button" className="primary" onClick={onSend}>
              {sent?.ok ? tx("roadmap.pipeline.step5.resend") : tx("roadmap.pipeline.step5.send")}
            </button>
            {sent && !sent.ok && (
              <span className="message error" role="status">
                {sent.text}
              </span>
            )}
            {sent?.ok && <span className="small muted">{sent.copy ? tx("roadmap.pipeline.step5.sentCopyLabel") : tx("roadmap.pipeline.step5.sentLabel")}</span>}
          </div>
        </section>
      )}
    </div>
  );
}
