// Pieces several companion tabs share: the selected build's data, the line an action leaves under its button, and
// pasting the player's own PoB code.

import { useCallback, useEffect, useRef, useState } from "react";
import { api, errorText, type GuideExport } from "../shared/api";
import { BUILD_NEEDS_RESTART } from "../shared/format";
import type { BuildEntry, EvalModeNow, ItemEval, ItemEvalMode, Marks, ResolvedPlan, Roadmap } from "../shared/types";
import { useEvent } from "../shared/useEvent";

const NO_MARKS: Marks = { targets_done: [], gems_done: [], character: null };

/**
 * The selected build as the build tabs read it: the build list, the plan, the marks and the app's roadmap figures.
 * All of it reloads when the builds change, the marks and the roadmap after a mark, and the roadmap when the level
 * changes, since the stage and the next target follow the level (the first load already has them).
 */
export function useSelectedBuild(level: number) {
  const [builds, setBuilds] = useState<BuildEntry[]>([]);
  const [selected, setSelected] = useState<string | null>(null);
  const [plan, setPlan] = useState<ResolvedPlan | null>(null);
  const [marks, setMarks] = useState<Marks>(NO_MARKS);
  const [roadmap, setRoadmap] = useState<Roadmap | null>(null);
  const [loaded, setLoaded] = useState(false);

  const refresh = useCallback(async () => {
    const [b, s, p, m, r] = await Promise.all([
      api.listBuilds(), api.getSettings(), api.getPlan(), api.getMarks(), api.getRoadmap(),
    ]);
    setBuilds(b);
    setSelected(s.selected_build);
    setPlan(p);
    setMarks(m);
    setRoadmap(r);
    setLoaded(true);
  }, []);
  const refreshMarks = useCallback(async () => {
    const [m, r] = await Promise.all([api.getMarks(), api.getRoadmap()]);
    setMarks(m);
    setRoadmap(r);
  }, []);

  useEffect(() => void refresh(), [refresh]);
  useEvent("builds-changed", () => void refresh());
  // A passive allocation can arrive without a level change or a tab switch.
  useEvent("progress-changed", () => void refreshMarks());
  const loadedLevel = useRef(level);
  useEffect(() => {
    if (loadedLevel.current === level) return;
    loadedLevel.current = level;
    void api.getRoadmap().then(setRoadmap);
  }, [level]);

  const marked = (action: Promise<void>) => void action.then(refreshMarks);
  return {
    builds,
    selected,
    plan,
    marks,
    roadmap,
    loaded,
    refresh,
    refreshMarks,
    markTarget: (id: string, done: boolean) => marked(api.markTarget(id, done)),
    markSupport: (id: string, support: string, done: boolean) => marked(api.markSupport(id, support, done)),
    markGem: (id: string, done: boolean) => marked(api.markGem(id, done)),
  };
}

/** The saved item evaluations, newest first, kept current as the evaluation key adds them. `null` until loaded. */
export function useItemEvals(): ItemEval[] | null {
  const [evals, setEvals] = useState<ItemEval[] | null>(null);
  const refresh = useCallback(() => void api.listItemEvals().then(setEvals), []);
  useEffect(refresh, [refresh]);
  useEvent("items-changed", refresh);
  return evals;
}

/**
 * How the evaluation key judges now, followed as the character moves. With `mode` and `level`, for settings not
 * saved yet; else by the saved ones.
 */
export function useEvalModeNow(mode?: ItemEvalMode, level?: number): EvalModeNow | null {
  const [now, setNow] = useState<EvalModeNow | null>(null);
  const refresh = useCallback(() => void api.evalModeNow(mode, level).then(setNow), [mode, level]);
  useEffect(refresh, [refresh]);
  useEvent("progress-changed", refresh);
  return now;
}

export interface Status {
  ok: boolean;
  text: string;
}

/** The text the action resolves to, or its error. */
export async function statusOf(action: Promise<string>): Promise<Status> {
  try {
    return { ok: true, text: await action };
  } catch (e) {
    return { ok: false, text: errorText(e) };
  }
}

export function StatusLine({ status }: { status: Status | null }) {
  if (!status) return null;
  return (
    <p className={`message ${status.ok ? "ok" : "error"}`} role="status">
      {status.text}
    </p>
  );
}

export function sentText({ path, copy }: GuideExport): string {
  const result = copy ? "기존 파일을 보존하고 별도 가이드로 보냈어요." : "게임에 보냈어요.";
  return `${result} ${path}${BUILD_NEEDS_RESTART ? " · 게임을 다시 시작하면 반영돼요" : ""}`;
}

/** Pasting a PoB code of the player's own character (spec 6.7.1); the code box empties once it worked. */
export function useCharacterImport(onChanged: () => void) {
  const [code, setCode] = useState("");
  const [result, setResult] = useState<Status | null>(null);
  const run = async (action: Promise<void>, ok: string) => {
    const status = await statusOf(action.then(() => ok));
    if (status.ok) setCode("");
    setResult(status);
    onChanged();
  };
  return {
    code,
    setCode,
    result,
    importCode: () => run(api.importCharacterTree(code), "캐릭터 트리를 불러왔어요."),
    clearTree: () => run(api.clearCharacterTree(), "비교 트리를 초기화했어요. 이후 로그부터 반영해요."),
  };
}

/** Reads a saved `.xml` file here; its text goes the same way as a pasted code. */
export function XmlFileButton({ onText }: { onText: (text: string) => void }) {
  const open = async (input: HTMLInputElement) => {
    const file = input.files?.[0];
    input.value = "";
    if (file) onText(await file.text());
  };
  return (
    <label className="file-button">
      .xml 열기
      <input type="file" accept=".xml,.txt" onChange={(e) => void open(e.target)} />
    </label>
  );
}
