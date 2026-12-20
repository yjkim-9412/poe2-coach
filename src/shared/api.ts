import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type {
  BuildEntry, ChatAnswer, EvalModeNow, HistoryLine, ItemEval, ItemEvalMode, Marks, ProgressView, ResolvedPlan, Roadmap,
  Settings, ToolStatus,
} from "./types";

/** The app's commands (src-tauri/src/commands.rs). Failures reject with a Korean message. */
export const api = {
  listBuilds: () => invoke<BuildEntry[]>("list_builds"),
  selectBuild: (file: string) => invoke<void>("select_build", { file }),
  getPlan: () => invoke<ResolvedPlan | null>("get_plan"),
  sendToGame: () => invoke<string>("send_to_game"),
  getProgress: () => invoke<ProgressView>("get_progress"),
  setCharacter: (name: string | null) => invoke<void>("set_character", { name }),
  setLevel: (level: number) => invoke<void>("set_level", { level }),
  getMarks: () => invoke<Marks>("get_marks"),
  markTarget: (nodeId: string, done: boolean) => invoke<void>("mark_target", { nodeId, done }),
  markGem: (gameId: string, done: boolean) => invoke<void>("mark_gem", { gameId, done }),
  /** A PoB code of the player's character; refused with the reason when it does not fit the build. */
  importCharacterTree: (code: string) => invoke<void>("import_character_tree", { code }),
  clearCharacterTree: () => invoke<void>("clear_character_tree"),
  getRoadmap: () => invoke<Roadmap | null>("get_roadmap"),
  /** Copies the selected build's PoB code and opens Solved Exile in the browser. */
  openInSolvedExile: () => invoke<void>("open_in_solved_exile"),
  getSettings: () => invoke<Settings>("get_settings"),
  saveSettings: (settings: Settings) => invoke<void>("save_settings", { settings }),
  listEvents: (day: string) => invoke<HistoryLine[]>("list_events", { day }),
  /** Newest first. */
  listItemEvals: () => invoke<ItemEval[]>("list_item_evals"),
  /** With the settings tab's unsaved choice, or the saved one when left out. */
  evalModeNow: (mode?: ItemEvalMode, evalLevel?: number) => invoke<EvalModeNow>("eval_mode_now", { mode, evalLevel }),
  /** Which AI tools are installed, in the order they are asked. Sends nothing. */
  aiStatus: () => invoke<ToolStatus[]>("ai_status"),
  /** Streams `chat-delta` / `chat-restart` while it waits for the whole answer. */
  chatSend: (question: string) => invoke<ChatAnswer>("chat_send", { question }),
  chatClear: () => invoke<void>("chat_clear"),
  /** Opens a cited page in the browser (POE2 sites only). */
  openLink: (url: string) => invoke<void>("open_link", { url }),
};

/**
 * Events the app sends: `card`, `item-card`, `item-card-close`, `items-changed`, `chat-delta`, `chat-restart`,
 * `builds-changed`, `progress-changed`, `history-changed` (a card was added to today's history).
 */
export function onEvent<T>(name: string, handler: (payload: T) => void): Promise<UnlistenFn> {
  return listen<T>(name, (e) => handler(e.payload));
}

export function errorText(e: unknown): string {
  return typeof e === "string" ? e : e instanceof Error ? e.message : String(e);
}
