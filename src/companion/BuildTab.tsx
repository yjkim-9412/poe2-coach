import { useState } from "react";
import { api, errorText } from "../shared/api";
import { GemSyncStatus } from "./GemSyncStatus";
import { PassiveStatus } from "./PassiveStatus";
import { gemStatus, nameOf, nextGemLevel, slotLabel, stageProgressText, STRONG_LABEL, timeText } from "../shared/format";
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
          {i.path || "파일"}: {i.messageKo}
          {i.candidates.length > 0 && ` (후보: ${i.candidates.join(", ")})`}
        </p>
      ))}
    </div>
  );
}

function BuildPicker({ builds, selected, onSelect }: { builds: BuildEntry[]; selected: string | null; onSelect: (file: string) => void }) {
  if (builds.length === 0) {
    return (
      <div className="panel">
        <p className="head">아직 빌드가 없어요</p>
        <p className="line">
          Claude나 Codex에게 <code>%USERPROFILE%\POE2Coach</code> 폴더에서 빌드를 조사해 달라고 해 보세요. 만든 파일이 여기에
          바로 나타나요.
        </p>
      </div>
    );
  }
  return (
    <div className="builds" role="group" aria-label="빌드 고르기">
      {builds.map((b) => (
        <button key={b.file} type="button" aria-pressed={b.file === selected} onClick={() => onSelect(b.file)}>
          <span>{b.name}</span>
          <span className={`badge ${b.errors.length ? "error" : b.warnings.length ? "warn" : ""}`}>
            {b.errors.length ? `오류 ${b.errors.length}개` : b.warnings.length ? `경고 ${b.warnings.length}개` : "문제 없음"} · {b.file}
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
            <th scope="col" style={{ width: "10%" }}>레벨</th>
            <th scope="col" style={{ width: "28%" }}>스킬 젬</th>
            <th scope="col" style={{ width: "40%" }}>보조 젬</th>
            <th scope="col" style={{ width: "22%" }}>상태</th>
          </tr>
        </thead>
        <tbody>
          {skills.map((k) => {
            const done = marks.gems_done.includes(k.gameId);
            const status = gemStatus(level, k.fromLevel, done, next);
            return (
              <tr key={k.gameId} className={status === "완료" ? "done" : status === "다음" ? "next" : ""}>
                <td>{k.fromLevel}</td>
                <td>
                  {nameOf(k)}
                  {k.noteKo && <div className="small muted">{k.noteKo}</div>}
                </td>
                <td>
                  {k.supports.length === 0 ? "—" : k.supports.map((s) => (
                    <label key={s.gameId} className="check small">
                      <input type="checkbox" aria-label={nameOf(k) + " 보조 " + s.nameEn}
                        checked={!!marks.supports_done?.[k.gameId]?.includes(s.gameId)}
                        onChange={(e) => onSupport(k.gameId, s.gameId, e.target.checked)} />
                      {s.nameEn}
                    </label>
                  ))}
                </td>
                <td>
                  <label className="check">
                    <input type="checkbox" checked={done} onChange={(e) => onMark(k.gameId, e.target.checked)} />
                    <span className={status === "다음" ? "status-next" : status === "예정" ? "status-later" : ""}>{status}</span>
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
          {s.avoid_ko.length > 0 && <p className="line">피할 것: {s.avoid_ko.join(", ")}</p>}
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
    return e.build === build && strong?.kind === "keyItem" && strong.nameKo === k.nameKo;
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
      <h2>핵심 아이템</h2>
      <p className="small muted">
        핵심 아이템 {items.length}개 중 {rows.filter((r) => r.at).length}개 발견 · 빌드 파일에 적힌 아이템이에요. 주우면 게임
        화면에 {STRONG_LABEL}으로 바로 알려 드려요.
      </p>
      <table>
        <thead>
          <tr>
            <th>부위</th>
            <th>아이템</th>
            <th>종류</th>
            <th>언제부터</th>
            <th>이유</th>
            <th>상태</th>
          </tr>
        </thead>
        <tbody>
          {rows.map(({ k, at }) => (
            <tr key={`${k.item.slot}-${k.item.ref}`}>
              <td>{slotLabel(k.item.slot)}</td>
              <td>
                <strong>{k.nameKo}</strong>
              </td>
              <td>
                {k.item.kind === "unique" ? "고유" : "베이스"}
                {k.item.min_item_level && ` · 아이템 레벨 ${k.item.min_item_level} 이상`}
              </td>
              <td>{k.item.from_stage ? (plan.stages[k.item.from_stage - 1]?.titleKo ?? `${k.item.from_stage}단계`) : "처음부터"}</td>
              <td>{k.item.why_ko}</td>
              <td className={at ? "fit-fit" : "muted"}>{at ? `✓ 발견 · ${timeText(at, true)}` : "● 아직"}</td>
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
              {inTree && <span className="badge"> 내 트리</span>}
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
      <h2>내 캐릭터 비교하기</h2>
      <PassiveStatus marks={marks} />
      <p className="small muted">
        PoB나 Solved Exile에서 내 캐릭터의 빌드 코드를 복사해 붙여 넣거나 내보낸 <code>.xml</code> 파일을 열면 찍은
        노드를 목표와 비교해요. 코드는 내 PC에서만 처리되며 AI로 전송하지 않아요.
      </p>
      {tree && (
        <p className="small">
          내 트리 · 확인된 노드 {tree.nodes.length}개
          {tree.unknown > 0 && ` · 현재 게임 데이터에 없는 노드 ${tree.unknown}개는 뺐어요`}
          {roadmap?.offPlan != null && ` · 계획 밖 노드 ${roadmap.offPlan.length}개`}{" "}
          <button type="button" className="link" onClick={() => void clearTree()}>
            비교 트리 초기화
          </button>
        </p>
      )}
      <div className="row paste-row">
        <textarea
          className="grow"
          rows={2}
          spellCheck={false}
          aria-label="내 캐릭터 빌드 코드나 XML"
          placeholder="빌드 코드나 XML 붙여넣기"
          value={code}
          onChange={(e) => setCode(e.target.value)}
        />
        <XmlFileButton onText={setCode} />
        <button type="button" disabled={!code.trim()} onClick={() => void importCode()}>
          비교하기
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
        .then(() => "빌드 코드를 복사하고 Solved Exile을 열었어요. Import → Paste code or link에 붙여 넣어 주세요."),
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
        <h2>빌드 고르기</h2>
        <BuildPicker builds={builds} selected={selected} onSelect={(f) => void select(f)} />
        {entry && <Issues title="오류를 해결해야 가이드를 사용할 수 있어요" issues={entry.errors} tone="error" />}
        {entry && <Issues title="참고할 점" issues={entry.warnings} tone="warn" />}
      </section>

      {plan && (
        <>
          <div className="row">
            <div className="grow">
              <p className="kicker">
                목표 빌드 · 조사: {plan.plan.researched_by} · 기준 패치 {plan.plan.patch}
              </p>
              <h1 className="page-title">{plan.plan.name}</h1>
              <p className="muted" style={{ marginTop: 6 }}>
                {plan.plan.summary_ko}
              </p>
            </div>
            <button
              type="button"
              disabled={!hasCode}
              title={hasCode ? "빌드 코드를 복사하고 Solved Exile을 열어요" : "이 빌드에는 PoB 코드가 없어요"}
              onClick={() => void openInSolvedExile()}
            >
              Solved Exile에서 열기
            </button>
            <button type="button" className="primary" onClick={() => void send()}>
              게임에 가이드 보내기
            </button>
          </div>
          <StatusLine status={sendResult} />

          <CharacterPaste id={id} marks={marks} roadmap={roadmap} onChange={() => void refreshMarks()} />

          <KeyItems plan={plan} build={selected} />

          <div className="stages" role="group" aria-label="레벨 구간">
            {plan.stages.map((s, i) => (
              <button key={i} type="button" aria-pressed={i === shownIndex} onClick={() => setStageIndex(i)}>
                레벨 {s.levels[0]}~{s.levels[1]} · {s.titleKo}
                {i === current && " · 현재 단계"}
                {roadmap?.stages[i] && ` · ${stageProgressText(roadmap.stages[i])}`}
              </button>
            ))}
          </div>

          {stage && (
            <>
              <div className="columns">
                <section className="section wide">
                  <h2>젬 세공 계획</h2>
                  <GemSyncStatus sync={marks.gemSync} onRefresh={refreshMarks} />
                  <GemTable plan={plan} stage={stage} level={level} marks={marks} onMark={markGem} onSupport={markSupport} />
                </section>
                <section className="section narrow">
                  <h2>장비 기준</h2>
                  <Slots stage={stage} />
                </section>
              </div>
              <section className="section">
                <h2>목표 노드</h2>
                <p className="small muted">
                  {roadmap?.stages[shownIndex] && `${stageProgressText(roadmap.stages[shownIndex])} · `}
                  찍은 노드는 표시해 두거나 위에 빌드 코드를 붙여 넣으면 레벨업 카드가 다음 목표로 넘어가요.
                </p>
                <Targets stage={stage} flags={flags} onMark={markTarget} />
              </section>
              {stage.tipsKo.length > 0 && (
                <section className="section">
                  <h2>팁</h2>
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
