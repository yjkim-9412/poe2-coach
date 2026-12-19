import { useCallback, useEffect, useState } from "react";
import { api, errorText } from "../shared/api";
import { useEvent } from "../shared/useEvent";
import { BUILD_NEEDS_RESTART, gemStatus, nameOf, nextGemLevel, slotLabel, stageProgressText, targetTaken } from "../shared/format";
import type { BuildEntry, Issue, Marks, ProgressView, ResolvedPlan, ResolvedStage, Roadmap } from "../shared/types";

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
          Claude나 Codex에게 <code>%USERPROFILE%\POE2Coach</code> 폴더에서 빌드를 조사해 달라고 하세요. 만든 파일이 여기에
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

function GemTable({ plan, stage, level, marks, onMark }: { plan: ResolvedPlan; stage: ResolvedStage; level: number; marks: Marks; onMark: OnMark }) {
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
                <td>{k.supports.map((s) => s.nameEn).join(", ") || "—"}</td>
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

function Targets({ stage, marks, onMark }: { stage: ResolvedStage; marks: Marks; onMark: OnMark }) {
  return (
    <div className="list">
      {stage.targets.map((t, i) => {
        // A node in the pasted tree stays taken whatever the box says, so its box is not offered.
        const inTree = !marks.targets_done.includes(t.nodeId) && targetTaken(marks, t.nodeId);
        return (
          <label key={t.nodeId} className="check panel">
            <input
              type="checkbox"
              checked={targetTaken(marks, t.nodeId)}
              disabled={inTree}
              onChange={(e) => onMark(t.nodeId, e.target.checked)}
            />
            <span>
              {i + 1}. {nameOf(t)}
              {inTree && <span className="badge"> 붙여 넣은 트리</span>}
              {t.noteKo && <span className="muted"> — {t.noteKo}</span>}
            </span>
          </label>
        );
      })}
    </div>
  );
}

/** Pasting a PoB code of the player's own character (spec 6.7.1). */
function CharacterPaste({ marks, roadmap, onChange }: { marks: Marks; roadmap: Roadmap | null; onChange: () => void }) {
  const [code, setCode] = useState("");
  const [result, setResult] = useState<{ ok: boolean; text: string } | null>(null);
  const tree = marks.character;

  const run = async (action: Promise<void>, ok: string) => {
    try {
      await action;
      setCode("");
      setResult({ ok: true, text: ok });
    } catch (e) {
      setResult({ ok: false, text: errorText(e) });
    }
    onChange();
  };

  // Reads the file here; the text goes the same way as a pasted one.
  const openFile = async (input: HTMLInputElement) => {
    const file = input.files?.[0];
    input.value = "";
    if (file) setCode(await file.text());
  };

  return (
    <section className="section">
      <h2>내 캐릭터 맞춰 보기</h2>
      <p className="small muted">
        PoB나 Solved Exile에서 내 캐릭터의 빌드 코드를 복사해 붙여 넣거나 내보낸 <code>.xml</code> 파일을 열면 찍은
        노드를 목표와 비교해요. 코드는 AI에 보내지 않아요.
      </p>
      {tree && (
        <p className="small">
          {tree.level ? `레벨 ${tree.level} ` : ""}캐릭터 트리 · 찍은 노드 {tree.nodes.length}개
          {tree.unknown > 0 && ` · 지금 게임 데이터에 없는 노드 ${tree.unknown}개는 뺐어요`}
          {roadmap?.offPlan != null && ` · 계획 밖 노드 ${roadmap.offPlan}개`}{" "}
          <button type="button" className="link" onClick={() => void run(api.clearCharacterTree(), "붙여 넣은 트리를 지웠어요.")}>
            지우기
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
        <label className="file-button">
          .xml 열기
          <input type="file" accept=".xml,.txt" onChange={(e) => void openFile(e.target)} />
        </label>
        <button type="button" disabled={!code.trim()} onClick={() => void run(api.importCharacterTree(code), "트리를 맞춰 봤어요.")}>
          맞춰 보기
        </button>
      </div>
      {result && (
        <p className={`message ${result.ok ? "ok" : "error"}`} role="status">
          {result.text}
        </p>
      )}
    </section>
  );
}

export function BuildTab({ progress }: { progress: ProgressView | null }) {
  const [builds, setBuilds] = useState<BuildEntry[]>([]);
  const [selected, setSelected] = useState<string | null>(null);
  const [plan, setPlan] = useState<ResolvedPlan | null>(null);
  const [marks, setMarks] = useState<Marks>({ targets_done: [], gems_done: [], character: null });
  const [roadmap, setRoadmap] = useState<Roadmap | null>(null);
  const [stageIndex, setStageIndex] = useState<number | null>(null);
  const [sendResult, setSendResult] = useState<{ ok: boolean; text: string } | null>(null);

  const refresh = useCallback(async () => {
    const [b, s, p, m, r] = await Promise.all([
      api.listBuilds(), api.getSettings(), api.getPlan(), api.getMarks(), api.getRoadmap(),
    ]);
    setBuilds(b);
    setSelected(s.selected_build);
    setPlan(p);
    setMarks(m);
    setRoadmap(r);
  }, []);

  const refreshMarks = useCallback(async () => {
    const [m, r] = await Promise.all([api.getMarks(), api.getRoadmap()]);
    setMarks(m);
    setRoadmap(r);
  }, []);

  useEffect(() => void refresh(), [refresh]);
  useEvent("builds-changed", () => void refresh());

  const select = async (file: string) => {
    setSendResult(null);
    setStageIndex(null);
    await api.selectBuild(file);
    await refresh();
  };

  const marked = (action: Promise<void>) => void action.then(refreshMarks);
  const markGem: OnMark = (id, done) => marked(api.markGem(id, done));
  const markTarget: OnMark = (id, done) => marked(api.markTarget(id, done));

  const run = async (action: Promise<string>) => {
    try {
      setSendResult({ ok: true, text: await action });
    } catch (e) {
      setSendResult({ ok: false, text: errorText(e) });
    }
  };
  const send = () =>
    run(api.sendToGame().then((path) => `게임에 보냈어요: ${path}${BUILD_NEEDS_RESTART ? " · 게임을 다시 시작하면 반영돼요" : ""}`));
  const openInSolvedExile = () =>
    run(
      api
        .openInSolvedExile()
        .then(() => "빌드 코드를 복사하고 Solved Exile을 열었어요. Import → Paste code or link에 붙여 넣으세요."),
    );

  const entry = builds.find((b) => b.file === selected) ?? null;
  const level = progress?.level ?? 0;
  const current = progress?.stage ?? null;
  const shownIndex = stageIndex ?? current ?? 0;
  const stage = plan?.stages[shownIndex] ?? null;

  return (
    <>
      <section className="section">
        <h2>빌드 고르기</h2>
        <BuildPicker builds={builds} selected={selected} onSelect={(f) => void select(f)} />
        {entry && <Issues title="고쳐야 가이드를 쓸 수 있어요" issues={entry.errors} tone="error" />}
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
              disabled={!plan.plan.pob_code?.trim()}
              title={plan.plan.pob_code?.trim() ? "빌드 코드를 복사하고 Solved Exile을 열어요" : "이 빌드에는 PoB 코드가 없어요"}
              onClick={() => void openInSolvedExile()}
            >
              Solved Exile에서 열기
            </button>
            <button type="button" className="primary" onClick={() => void send()}>
              게임에 가이드 보내기
            </button>
          </div>
          {sendResult && (
            <p className={`message ${sendResult.ok ? "ok" : "error"}`} role="status">
              {sendResult.text}
            </p>
          )}

          <CharacterPaste marks={marks} roadmap={roadmap} onChange={() => void refreshMarks()} />

          <div className="stages" role="group" aria-label="레벨 구간">
            {plan.stages.map((s, i) => (
              <button key={i} type="button" aria-pressed={i === shownIndex} onClick={() => setStageIndex(i)}>
                레벨 {s.levels[0]}–{s.levels[1]} · {s.titleKo}
                {i === current && " · 지금"}
                {roadmap?.stages[i] && ` · ${stageProgressText(roadmap.stages[i])}`}
              </button>
            ))}
          </div>

          {stage && (
            <>
              <div className="columns">
                <section className="section wide">
                  <h2>젬 세공 계획</h2>
                  <GemTable plan={plan} stage={stage} level={level} marks={marks} onMark={markGem} />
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
                <Targets stage={stage} marks={marks} onMark={markTarget} />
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
