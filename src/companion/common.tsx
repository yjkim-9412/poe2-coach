import { tx, useLanguage } from "../shared/i18n";
// Pieces several companion tabs share: the selected build's data, the line an action leaves under its button, and
// pasting the player's own PoB code.

import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { api, errorText, type GuideExport } from "../shared/api";
import { newestOnly } from "../shared/characters";
import { BUILD_NEEDS_RESTART } from "../shared/format";
import type { BuildEntry, EvalModeNow, ItemEval, ItemEvalMode, Marks, ResolvedPlan, Roadmap } from "../shared/types";
import { useEvent } from "../shared/useEvent";

const NO_MARKS: Marks = { targets_done: [], gems_done: [], character: null };

/** One read of what the build tabs show, with the character it is: its writes carry that id. */
interface BuildRead {
  id: string;
  builds: BuildEntry[];
  selected: string | null;
  plan: ResolvedPlan | null;
  marks: Marks;
  roadmap: Roadmap | null;
}

/**
 * The selected build as the build tabs read it: the build list, the plan, the marks and the app's roadmap figures, with
 * `id`, the character they are. All of it reloads when the builds change (a switch sends that too), the marks and the
 * roadmap after a mark, and the roadmap when the level changes, since the stage and the next target follow the level
 * (the first load already has them). Only the newest read is shown. A write carries `id`; one refused because another
 * character is current by then reloads everything.
 */
export function useSelectedBuild(level: number) {
  const [id, setId] = useState<string | null>(null);
  const [builds, setBuilds] = useState<BuildEntry[]>([]);
  const [selected, setSelected] = useState<string | null>(null);
  const [plan, setPlan] = useState<ResolvedPlan | null>(null);
  const [marks, setMarks] = useState<Marks>(NO_MARKS);
  const [roadmap, setRoadmap] = useState<Roadmap | null>(null);
  const [loaded, setLoaded] = useState(false);

  const show = useMemo(
    () =>
      newestOnly<BuildRead>((r) => {
        setId(r.id);
        setBuilds(r.builds);
        setSelected(r.selected);
        setPlan(r.plan);
        setMarks(r.marks);
        setRoadmap(r.roadmap);
        setLoaded(true);
      }),
    [],
  );
  const refresh = useCallback(
    () =>
      show(
        // The id first: marks read after it are at least as new, and a write with an older id is refused, not misplaced.
        api.currentCharacter().then(async (id) => {
          const [builds, selected, plan, marks, roadmap] = await Promise.all([
            api.listBuilds(), api.getSelectedBuild(), api.getPlan(), api.getMarks(), api.getRoadmap(),
          ]);
          return { id, builds, selected, plan, marks, roadmap };
        }),
      ),
    [show],
  );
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

  /** A write for the character shown; refused (a switch came in between) or not, what is shown is read again. */
  const marked = (write: (id: string) => Promise<void>) => {
    if (id !== null) void write(id).then(refreshMarks, refresh);
  };
  return {
    id,
    builds,
    selected,
    plan,
    marks,
    roadmap,
    loaded,
    refresh,
    refreshMarks,
    markTarget: (nodeId: string, done: boolean) => marked((id) => api.markTarget(id, nodeId, done)),
    markSupport: (gameId: string, support: string, done: boolean) => marked((id) => api.markSupport(id, gameId, support, done)),
    markGem: (gameId: string, done: boolean) => marked((id) => api.markGem(id, gameId, done)),
  };
}

/** The saved item evaluations, newest first, kept current as the evaluation key adds them. `null` until loaded. */
export function useItemEvals(): ItemEval[] | null {
  const language = useLanguage();
  const [evals, setEvals] = useState<ItemEval[] | null>(null);
  const show = useMemo(() => newestOnly<ItemEval[]>(setEvals), []);
  const refresh = useCallback(() => void show(api.listItemEvals()), [show]);
  useEffect(refresh, [refresh, language]);
  useEvent("items-changed", refresh);
  return evals;
}

/**
 * How the evaluation key judges now, followed as the character moves. With `mode` and `level`, for settings not
 * saved yet; else by the saved ones.
 */
export function useEvalModeNow(mode?: ItemEvalMode, level?: number): EvalModeNow | null {
  const language = useLanguage();
  const [now, setNow] = useState<EvalModeNow | null>(null);
  const show = useMemo(() => newestOnly<EvalModeNow>(setNow), []);
  const refresh = useCallback(() => void show(api.evalModeNow(mode, level)), [mode, level, show]);
  useEffect(refresh, [refresh, language]);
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
  const result = copy ? tx("common.guideSentCopy") : tx("common.guideSent");
  return `${result} ${path}${BUILD_NEEDS_RESTART ? " · " + tx("common.guideNeedsRestart") : ""}`;
}

/**
 * Pasting a PoB code of the player's own character (spec 6.7.1) on character `id`'s page; the code box empties once it
 * worked. Refused once another character is current.
 */
export function useCharacterImport(id: string | null, onChanged: () => void) {
  const [code, setCode] = useState("");
  const [result, setResult] = useState<Status | null>(null);
  const run = async (write: (id: string) => Promise<void>, ok: string) => {
    if (id === null) return;
    const status = await statusOf(write(id).then(() => ok));
    if (status.ok) setCode("");
    setResult(status);
    onChanged();
  };
  return {
    code,
    setCode,
    result,
    importCode: () => run((id) => api.importCharacterTree(id, code), tx("common.characterTreeImported")),
    clearTree: () => run((id) => api.clearCharacterTree(id), tx("common.characterTreeCleared")),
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
      {tx("common.openXml")}
      <input type="file" accept=".xml,.txt" onChange={(e) => void open(e.target)} />
    </label>
  );
}
