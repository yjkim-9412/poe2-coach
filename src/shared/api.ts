import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type { BuildEntry, HistoryLine, ItemEval, Marks, ProgressView, ResolvedPlan, Settings } from "./types";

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
  getSettings: () => invoke<Settings>("get_settings"),
  saveSettings: (settings: Settings) => invoke<void>("save_settings", { settings }),
  listEvents: (day: string) => invoke<HistoryLine[]>("list_events", { day }),
  /** Newest first. */
  listItemEvals: () => invoke<ItemEval[]>("list_item_evals"),
  /** Resolves when Claude answers with the credentials the app finds. */
  claudeStatus: () => invoke<void>("claude_status"),
};

/**
 * Events the app sends: `card`, `item-card`, `item-card-close`, `items-changed`, `builds-changed`,
 * `progress-changed`, `overlay-visible`.
 */
export function onEvent<T>(name: string, handler: (payload: T) => void): Promise<UnlistenFn> {
  return listen<T>(name, (e) => handler(e.payload));
}

export function errorText(e: unknown): string {
  return typeof e === "string" ? e : e instanceof Error ? e.message : String(e);
}
