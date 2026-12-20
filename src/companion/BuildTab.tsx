import { tx, language } from "../shared/i18n";
import { useState } from "react";
import { api, errorText } from "../shared/api";
import { GemSyncStatus } from "./GemSyncStatus";
import { PassiveStatus } from "./PassiveStatus";
import { gemStatus, nameOf, nextGemLevel, slotLabel, stageProgressText, strongLabel, timeText } from "../shared/format";
import type {
  BuildEntry, Issue, ItemEval, Marks, ProgressView, ResolvedKeyItem, ResolvedPlan, ResolvedStage, Roadmap, TargetProgress,
} from "../shared/types";
import {
  sentText, statusOf, StatusLine, useCharacterImport, useItemEvals, useSelectedBuild, XmlFileButton, type Status,
} from "./common";

function Issues({ title, issues, tone }: { title: string; issues: Issue[]; tone: "error" | "warn" }) {
  if (issues.length === 0) return null;
  return (
    <div className={`panel ${tone}`}>
      <p className="head">{title}</p>
      {issues.map((i, n) => (
        <p key={n} className="line">
          {i.path || tx("build.fileFallback")}: {i.messageKo}
          {i.candidates.length > 0 && " " + tx("build.candidates", { list: i.candidates.join(", ") })}
        </p>
      ))}
    </div>
  );
}

function BuildPicker({ builds, selected, onSelect }: { builds: BuildEntry[]; selected: string | null; onSelect: (file: string) => void }) {
  if (builds.length === 0) {
    return (
      <div className="panel">
        <p className="head">{tx("build.emptyTitle")}</p>
        <p className="line">
          {tx("build.emptyBody", { path: "%USERPROFILE%\\POE2Coach" })}

        </p>
      </div>
    );
  }
  return (
    <div className="builds" role="group" aria-label={tx("build.selectAriaLabel")}>
      {builds.map((b) => (
        <button key={b.file} type="button" aria-pressed={b.file === selected} onClick={() => onSelect(b.file)}>
          <span>{b.name}</span>
          <span className={`badge ${b.errors.length ? "error" : b.warnings.length ? "warn" : ""}`}>
            {b.errors.length ? tx("build.badgeErrors", { count: b.errors.length }) : b.warnings.length ? tx("build.badgeWarnings", { count: b.warnings.length }) : tx("build.badgeOk")} · {b.file}
          </span>
        </button>
      ))}
    </div>
  );
}

type OnMark = (id: string, done: boolean) => void;

function GemTable({ plan, stage, level, marks, onMark, onSupport }: {
  plan: ResolvedPlan; stage: ResolvedStage; level: number; marks: Marks; onMark: OnMark;
  onSupport: (id: string, support: string, done: boolean) => void;
}) {
  const next = nextGemLevel(plan.stages.flatMap((s) => s.skills.map((k) => k.fromLevel)), level);
  const skills = [...stage.skills].sort((a, b) => a.fromLevel - b.fromLevel);
  return (
    <div className="table-wrap">
      <table>
        <thead>
          <tr>
            <th scope="col" style={{ width: "10%" }}>{tx("build.gems.colLevel")}</th>
            <th scope="col" style={{ width: "28%" }}>{tx("build.gems.colSkill")}</th>
            <th scope="col" style={{ width: "40%" }}>{tx("build.gems.colSupport")}</th>
            <th scope="col" style={{ width: "22%" }}>{tx("build.gems.colStatus")}</th>
          </tr>
        </thead>
        <tbody>
          {skills.map((k) => {
            const done = marks.gems_done.includes(k.gameId);
            const status = gemStatus(level, k.fromLevel, done, next);
            return (
              <tr key={k.gameId} className={status === "done" ? "done" : status === "next" ? "next" : ""}>
                <td>{k.fromLevel}</td>
                <td>
                  {nameOf(k)}
                  {k.noteKo && <div className="small muted">{k.noteKo}</div>}
                </td>
                <td>
                  {k.supports.length === 0 ? "—" : k.supports.map((s) => (
                    <label key={s.gameId} className="check small">
                      <input type="checkbox" aria-label={tx("build.gems.supportCheckboxAria", { skill: nameOf(k), support: s.nameEn })}
                        checked={!!marks.supports_done?.[k.gameId]?.includes(s.gameId)}
                        onChange={(e) => onSupport(k.gameId, s.gameId, e.target.checked)} />
                      {s.nameEn}
                    </label>
                  ))}
                </td>
                <td>
                  <label className="check">
                    <input type="checkbox" checked={done} onChange={(e) => onMark(k.gameId, e.target.checked)} />
                    <span className={status === "next" ? "status-next" : status === "later" ? "status-later" : ""}>{tx(`build.gems.status.${status}`)}</span>
                  </label>
                </td>
              </tr>
            );
          })}
        </tbody>
      </table>
    </div>
  );
}

function Slots({ stage }: { stage: ResolvedStage }) {
  return (
    <div className="list">
      {stage.slots.map((s, i) => (
        <div key={i} className="panel">
          <p className="head">
            {slotLabel(s.slot)}
            {s.base_types_ko.length > 0 && ` · ${s.base_types_ko.join(", ")}`}
          </p>
          {s.wanted_mods_ko.length > 0 && <p className="line">{s.wanted_mods_ko.join(" → ")}</p>}
          {s.avoid_ko.length > 0 && <p className="line">{tx("build.slots.avoid", { list: s.avoid_ko.join(", ") })}</p>}
          {s.note_ko && <p className="line">{s.note_ko}</p>}
        </div>
      ))}
    </div>
  );
}

/** When the evaluation key last found this key item under this build (★ 강력 추천); `evals` come newest first. */
function foundAt(evals: ItemEval[], build: string | null, k: ResolvedKeyItem): string | null {
  const hit = evals.find((e) => {
    const strong = e.app?.strong;
    return e.build === build && strong?.kind === "keyItem" && (strong.nameKo === k.nameKo || strong.nameKo === k.item.ref);
  });
  return hit?.at ?? null;
}

/** The build file's key items, and which ones the evaluation key has found. */
function KeyItems({ plan, build }: { plan: ResolvedPlan; build: string | null }) {
  const evals = useItemEvals() ?? [];
  const items = plan.keyItems ?? [];
  if (items.length === 0) return null;
  const rows = items.map((k) => ({ k, at: foundAt(evals, build, k) }));
  return (
    <section className="section">
      <h2>{tx("build.keyItems.heading")}</h2>
      <p className="small muted">
        {tx("build.keyItems.summary", { total: items.length, found: rows.filter((r) => r.at).length, strong: strongLabel() })}

      </p>
      <table>
        <thead>
          <tr>
            <th>{tx("build.keyItems.colSlot")}</th>
            <th>{tx("build.keyItems.colItem")}</th>
            <th>{tx("build.keyItems.colKind")}</th>
            <th>{tx("build.keyItems.colFrom")}</th>
            <th>{tx("build.keyItems.colReason")}</th>
            <th>{tx("build.keyItems.colStatus")}</th>
          </tr>
        </thead>
        <tbody>
          {rows.map(({ k, at }) => (
            <tr key={`${k.item.slot}-${k.item.ref}`}>
              <td>{slotLabel(k.item.slot)}</td>
              <td>
                <strong>{language() === "en" ? k.item.ref : k.nameKo}</strong>
              </td>
              <td>
                {k.item.kind === "unique" ? tx("build.keyItems.kindUnique") : tx("build.keyItems.kindBase")}
                {k.item.min_item_level && " · " + tx("build.keyItems.minItemLevel", { level: k.item.min_item_level })}
              </td>
              <td>{k.item.from_stage ? (plan.stages[k.item.from_stage - 1]?.titleKo ?? tx("build.keyItems.stageFallback", { stage: k.item.from_stage })) : tx("build.keyItems.fromStart")}</td>
              <td>{k.item.why_ko}</td>
              <td className={at ? "fit-fit" : "muted"}>{at ? tx("build.keyItems.statusFound", { time: timeText(at, true) }) : tx("build.keyItems.statusPending")}</td>
            </tr>
          ))}
        </tbody>
      </table>
    </section>
  );
}

/** Taken and in-tree flags come from the app's roadmap, as on the 패시브 로드맵 tab. */
function Targets({ stage, flags, onMark }: { stage: ResolvedStage; flags: Map<string, TargetProgress>; onMark: OnMark }) {
  return (
    <div className="list">
      {stage.targets.map((t, i) => {
        // A node in the pasted tree stays taken whatever the box says, so its box is not offered.
        const inTree = flags.get(t.nodeId)?.inTree ?? false;
        return (
          <label key={t.nodeId} className="check panel">
            <input
              type="checkbox"
              checked={flags.get(t.nodeId)?.taken ?? false}
              disabled={inTree}
              onChange={(e) => onMark(t.nodeId, e.target.checked)}
            />
            <span>
              {i + 1}. {nameOf(t)}
              {inTree && <span className="badge"> {tx("build.targets.inTreeBadge")}</span>}
              {t.noteKo && <span className="muted"> — {t.noteKo}</span>}
            </span>
          </label>
        );
      })}
    </div>
  );
}

/** Pasting a PoB code of character `id`'s (spec 6.7.1). */
function CharacterPaste({
  id,
  marks,
  roadmap,
  onChange,
}: {
  id: string | null;
  marks: Marks;
  roadmap: Roadmap | null;
  onChange: () => void;
}) {
  const { code, setCode, result, importCode, clearTree } = useCharacterImport(id, onChange);
  const tree = marks.character;

  return (
    <section className="section">
      <h2>{tx("build.characterPaste.heading")}</h2>
      <PassiveStatus marks={marks} />
      <p className="small muted">
        {tx("build.characterPaste.description")}

      </p>
      {tree && (
        <p className="small">
          {tx("build.characterPaste.treeSummary", { count: tree.nodes.length })}
          {tree.unknown > 0 && " · " + tx("build.characterPaste.unknownNodes", { count: tree.unknown })}
          {roadmap?.offPlan != null && " · " + tx("build.characterPaste.offPlanNodes", { count: roadmap.offPlan.length })}
          <button type="button" className="link" onClick={() => void clearTree()}>
            {tx("build.characterPaste.resetTree")}
          </button>
        </p>
      )}
      <div className="row paste-row">
        <textarea
          className="grow"
          rows={2}
          spellCheck={false}
          aria-label={tx("build.characterPaste.inputAriaLabel")}
          placeholder={tx("build.characterPaste.inputPlaceholder")}
          value={code}
          onChange={(e) => setCode(e.target.value)}
        />
        <XmlFileButton onText={setCode} />
        <button type="button" disabled={!code.trim()} onClick={() => void importCode()}>
          {tx("build.characterPaste.compareButton")}
        </button>
      </div>
      <StatusLine status={result} />
    </section>
  );
}

export function BuildTab({ progress }: { progress: ProgressView | null }) {
  const level = progress?.level ?? 0;
  const { id, builds, selected, plan, marks, roadmap, refresh, refreshMarks, markTarget, markGem, markSupport } = useSelectedBuild(level);
  const [stageIndex, setStageIndex] = useState<number | null>(null);
  const [sendResult, setSendResult] = useState<Status | null>(null);

  /** For the character shown; refused or not, what is shown is read again. */
  const select = async (file: string) => {
    if (id === null) return;
    setSendResult(null);
    setStageIndex(null);
    try {
      await api.selectBuild(id, file);
    } catch (e) {
      setSendResult({ ok: false, text: errorText(e) });
    }
    await refresh();
  };

  const run = async (action: Promise<string>) => setSendResult(await statusOf(action));
  const send = () => run(api.sendToGame().then(sentText));
  const openInSolvedExile = () =>
    run(
      api
        .openInSolvedExile()
        .then(() => tx("build.solvedExileOpened")),
    );

  const entry = builds.find((b) => b.file === selected) ?? null;
  const current = progress?.stage ?? null;
  const shownIndex = stageIndex ?? current ?? 0;
  const stage = plan?.stages[shownIndex] ?? null;
  const hasCode = Boolean(plan?.plan.pob_code?.trim());
  const flags = new Map(roadmap?.targets.map((t) => [t.nodeId, t]));

  return (
    <>
      <section className="section">
        <h2>{tx("build.selectHeading")}</h2>
        <BuildPicker builds={builds} selected={selected} onSelect={(f) => void select(f)} />
        {entry && <Issues title={tx("build.errorsTitle")} issues={entry.errors} tone="error" />}
        {entry && <Issues title={tx("build.warningsTitle")} issues={entry.warnings} tone="warn" />}
      </section>

      {plan && (
        <>
          <div className="row">
            <div className="grow">
              <p className="kicker">
                {tx("build.kicker", { researcher: plan.plan.researched_by, patch: plan.plan.patch })}
              </p>
              <h1 className="page-title">{plan.plan.name}</h1>
              <p className="muted" style={{ marginTop: 6 }}>
                {plan.plan.summary_ko}
              </p>
            </div>
            <button
              type="button"
              disabled={!hasCode}
              title={hasCode ? tx("build.openSolvedExileTitle") : tx("build.noPobCodeTitle")}
              onClick={() => void openInSolvedExile()}
            >
              {tx("build.openSolvedExile")}
            </button>
            <button type="button" className="primary" onClick={() => void send()}>
              {tx("build.sendToGame")}
            </button>
          </div>
          <StatusLine status={sendResult} />

          <CharacterPaste id={id} marks={marks} roadmap={roadmap} onChange={() => void refreshMarks()} />

          <KeyItems plan={plan} build={selected} />

          <div className="stages" role="group" aria-label={tx("build.stagesAriaLabel")}>
            {plan.stages.map((s, i) => (
              <button key={i} type="button" aria-pressed={i === shownIndex} onClick={() => setStageIndex(i)}>
                {tx("build.stageButton", { start: s.levels[0], end: s.levels[1], title: s.titleKo })}
                {i === current && " · " + tx("build.stageCurrent")}
                {roadmap?.stages[i] && ` · ${stageProgressText(roadmap.stages[i])}`}
              </button>
            ))}
          </div>

          {stage && (
            <>
              <div className="columns">
                <section className="section wide">
                  <h2>{tx("build.gems.heading")}</h2>
                  <GemSyncStatus sync={marks.gemSync} onRefresh={refreshMarks} />
                  <GemTable plan={plan} stage={stage} level={level} marks={marks} onMark={markGem} onSupport={markSupport} />
                </section>
                <section className="section narrow">
                  <h2>{tx("build.slots.heading")}</h2>
                  <Slots stage={stage} />
                </section>
              </div>
              <section className="section">
                <h2>{tx("build.targets.heading")}</h2>
                <p className="small muted">
                  {roadmap?.stages[shownIndex] && `${stageProgressText(roadmap.stages[shownIndex])} · `}
                  {tx("build.targets.hint")}
                </p>
                <Targets stage={stage} flags={flags} onMark={markTarget} />
              </section>
              {stage.tipsKo.length > 0 && (
                <section className="section">
                  <h2>{tx("build.tips.heading")}</h2>
                  <ul>
                    {stage.tipsKo.map((t) => (
                      <li key={t}>{t}</li>
                    ))}
                  </ul>
                </section>
              )}
            </>
          )}
        </>
      )}
    </>
  );
}
