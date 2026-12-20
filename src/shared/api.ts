import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type {
  AccountView, BuildEntry, ChatAi, ChatReply, ChatView, EvalModeNow, HistoryLine, ItemEval, ItemEvalMode, Marks, Provider, ProgressView,
  ResolvedPlan, Roadmap, Settings,
} from "./types";

export interface HotkeyStatus {
  inFront: boolean;
  gameElevated: boolean | null;
  coachElevated: boolean | null;
  registered: string[];
  failures: string[];
  lastPress: string | null;
  lastEval: string | null;
  hidden: boolean;
}

export interface GuideExport {
  path: string;
  copy: boolean;
}

/** The app's commands (src-tauri/src/commands.rs). Failures reject with a Korean message. */
export const api = {
  listBuilds: () => invoke<BuildEntry[]>("list_builds"),
  selectBuild: (file: string) => invoke<void>("select_build", { file }),
  getPlan: () => invoke<ResolvedPlan | null>("get_plan"),
  sendToGame: () => invoke<GuideExport>("send_to_game"),
  getProgress: () => invoke<ProgressView>("get_progress"),
  setLevel: (level: number) => invoke<void>("set_level", { level }),
  getMarks: () => invoke<Marks>("get_marks"),
  syncCharacterGems: () => invoke<void>("sync_character_gems"),
  markTarget: (nodeId: string, done: boolean) => invoke<void>("mark_target", { nodeId, done }),
  markSupport: (gameId: string, supportId: string, done: boolean) => invoke<void>("mark_support", { gameId, supportId, done }),
  markGem: (gameId: string, done: boolean) => invoke<void>("mark_gem", { gameId, done }),
  /** A PoB code of the player's character; refused with the reason when it does not fit the build. */
  importCharacterTree: (code: string) => invoke<void>("import_character_tree", { code }),
  clearCharacterTree: () => invoke<void>("clear_character_tree"),
  getRoadmap: () => invoke<Roadmap | null>("get_roadmap"),
  /** Copies the selected build's PoB code and opens Solved Exile in the browser. */
  openInSolvedExile: () => invoke<void>("open_in_solved_exile"),
  getSettings: () => invoke<Settings>("get_settings"),
  getSelectedBuild: () => invoke<string | null>("get_selected_build"),
  saveSettings: (settings: Settings) => invoke<void>("save_settings", { settings }),
  listEvents: (day: string) => invoke<HistoryLine[]>("list_events", { day }),
  /** Newest first. */
  hotkeyStatus: () => invoke<HotkeyStatus>("hotkey_status"),
  quickClipboardEval: () => invoke<string>("quick_clipboard_eval"),
  listItemEvals: () => invoke<ItemEval[]>("list_item_evals"),
  /** With the settings tab's unsaved choice, or the saved one when left out. */
  evalModeNow: (mode?: ItemEvalMode, evalLevel?: number) => invoke<EvalModeNow>("eval_mode_now", { mode, evalLevel }),
  /**
   * The AIs' sign-in and usage as last checked. Checks again in the background when `refresh` is set or a state is
   * over two minutes old; results come as `ai-accounts`. Sends no question.
   */
  aiAccounts: (refresh = false) => invoke<AccountView[]>("ai_accounts", { refresh }),
  /** Opens the AI's own sign-in window; the AI is checked again when it closes. */
  aiLogin: (provider: Provider) => invoke<void>("ai_login", { provider }),
  setChatAi: (ai: ChatAi) => invoke<void>("set_chat_ai", { ai }),
  /**
   * Streams `chat-delta` / `chat-restart` while it waits for the whole answer. `retryWith` asks that AI once instead
   * of the picked one.
   */
  chatSend: (question: string, retryWith: Provider | null = null) =>
    invoke<ChatReply>("chat_send", { question, retryWith }),
  chatHistory: () => invoke<ChatView>("chat_history"),
  chatSelect: (id: number | null) => invoke<ChatView>("chat_select", { id }),
  chatDelete: (id: number) => invoke<ChatView>("chat_delete", { id }),
  /** Opens a cited page in the browser (POE2 sites only). */
  openLink: (url: string) => invoke<void>("open_link", { url }),
};

/**
 * Events the app sends: `card`, `item-card`, `item-card-close`, `items-changed`, `chat-delta`, `chat-restart`,
 * `builds-changed`, `progress-changed`, `history-changed` (a card was added to today's history), `ai-accounts`
 * (`AccountView[]`), `character-switched` (`CharacterSwitched`; the switch also sends the changed events of what the
 * tabs show), `characters-changed` (the roster: seen names, levels, last play), `startup-notice` (`StartupNotice`).
 */
export function onEvent<T>(name: string, handler: (payload: T) => void): Promise<UnlistenFn> {
  return listen<T>(name, (e) => handler(e.payload));
}

export function errorText(e: unknown): string {
  return typeof e === "string" ? e : e instanceof Error ? e.message : String(e);
}
