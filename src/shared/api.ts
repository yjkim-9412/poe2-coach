import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type {
  AccountView, BuildEntry, FoundPaths, ChatAi, ChatReply, ChatView, EvalModeNow, HistoryLine, ItemEval, ItemEvalMode, Marks, PobProposal,
  Provider, ProgressView, ResolvedPlan, Roadmap, RosterView, Settings, Startup,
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

/**
 * The app's commands (src-tauri/src/commands.rs). Failures reject with a localized message. A command that writes a
 * character's records takes the id of the character the page was rendered for (`id`): one from before a switch is
 * refused, and the page reads again.
 */
export const api = {
  listBuilds: () => invoke<BuildEntry[]>("list_builds"),
  /** Into character `id`'s records, whether or not it is current (settings › 캐릭터 picks on any row). */
  selectBuild: (id: string, file: string) => invoke<void>("select_build", { id, file }),
  /** The current character's id, for pages that write its records. */
  currentCharacter: () => invoke<string>("current_character"),
  getPlan: () => invoke<ResolvedPlan | null>("get_plan"),
  sendToGame: () => invoke<GuideExport>("send_to_game"),
  getProgress: () => invoke<ProgressView>("get_progress"),
  foundPaths: () => invoke<FoundPaths>("found_paths"),
  refindLog: () => invoke<FoundPaths>("refind_log"),
  /** [직접 고르기] on the game log: the open-file dialog; the picked path (now the log followed), or null. */
  chooseLogFile: () => invoke<string | null>("choose_log_file"),
  /** `id`: `ProgressView.id`. */
  setLevel: (id: string, level: number) => invoke<void>("set_level", { id, level }),
  getMarks: () => invoke<Marks>("get_marks"),
  syncCharacterGems: () => invoke<void>("sync_character_gems"),
  markTarget: (id: string, nodeId: string, done: boolean) => invoke<void>("mark_target", { id, nodeId, done }),
  markSupport: (id: string, gameId: string, supportId: string, done: boolean) =>
    invoke<void>("mark_support", { id, gameId, supportId, done }),
  markGem: (id: string, gameId: string, done: boolean) => invoke<void>("mark_gem", { id, gameId, done }),
  /** A PoB code of the player's character; refused with the reason when it does not fit the build. */
  importCharacterTree: (id: string, code: string) => invoke<void>("import_character_tree", { id, code }),
  clearCharacterTree: (id: string) => invoke<void>("clear_character_tree", { id }),
  getRoadmap: () => invoke<Roadmap | null>("get_roadmap"),
  /** Copies the selected build's PoB code and opens Solved Exile in the browser. */
  openInSolvedExile: () => invoke<void>("open_in_solved_exile"),
  getSettings: () => invoke<Settings>("get_settings"),
  setLanguage: (language: Settings["language"]) => invoke<void>("set_language", { language }),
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
  /** The question about character `id`'s PoB file, looked for first; null when there is nothing to ask. */
  pobProposal: (id: string) => invoke<PobProposal | null>("pob_proposal", { id }),
  /**
   * [맞아요] on `path`, the file shown (`PobProposal.path`): it becomes the character's, read at once when it is the
   * current character. Refused when the file asked about changed since it was shown, or another character has it.
   */
  confirmPobFile: (id: string, path: string) => invoke<void>("confirm_pob_file", { id, path }),
  /** [다른 파일]: the open-file dialog in the PoB folder; the picked file's name, or null when it was closed. */
  choosePobFile: (id: string) => invoke<string | null>("choose_pob_file", { id }),
  /** The character selection screen and settings › 캐릭터; names stay in the app. */
  listCharacters: () => invoke<RosterView>("list_characters"),
  /** [이 캐릭터로 시작], [이 캐릭터로], [되돌리기]. Refused for an archived or unknown id, and after a failed move. */
  switchCharacter: (id: string) => invoke<void>("switch_character", { id }),
  /** [+ 등록] on a name in '로그에서 본 이름', with the class and level the log showed. Never switches; the new id. */
  registerCharacter: (name: string) => invoke<string>("register_character", { name }),
  /** [직접 적어서 등록]: refused while '로그에서 본 이름' lists a name. The new id. */
  registerManual: (name: string, cls: string, level: number) => invoke<string>("register_manual", { name, class: cls, level }),
  /** [숨기기] on a name in '로그에서 본 이름'. */
  hideName: (name: string) => invoke<void>("hide_name", { name }),
  /** "숨긴 이름 N개 · 다시 보기": listed again when the log next shows them. */
  showHiddenNames: () => invoke<void>("show_hidden_names"),
  /** [보관]: refused for the current character. */
  archiveCharacter: (id: string) => invoke<void>("archive_character", { id }),
  /** [되살리기]. */
  unarchiveCharacter: (id: string) => invoke<void>("unarchive_character", { id }),
  /**
   * [기록 지우기], after the screen's "되돌릴 수 없어요" confirmation: archived characters only. The folder goes to the
   * Recycle Bin; a rejection may say the character is off the list but its folder stayed.
   */
  deleteCharacter: (id: string) => invoke<void>("delete_character", { id }),
  /** 자동 전환. */
  setAutoSwitch: (on: boolean) => invoke<void>("set_auto_switch", { on }),
  /** 자동으로 바뀔 때 게임 위에 알리기. */
  setToastOnSwitch: (on: boolean) => invoke<void>("set_toast_on_switch", { on }),
  /** The start-up line or switch (spec 6.4), sent maybe before the window listened; cleared once read. */
  takeStartupNotice: () => invoke<Startup>("take_startup_notice"),
};

/**
 * Events the app sends: `card`, `item-card`, `item-card-close`, `items-changed`, `chat-delta`, `chat-restart`,
 * `builds-changed`, `progress-changed`, `history-changed` (a card was added to today's history), `ai-accounts`
 * (`AccountView[]`), `character-switched` (`CharacterSwitched`; the switch also sends the changed events of what the
 * tabs show), `characters-changed` (the roster: seen names, levels, last play, a name registered or hidden, a character
 * archived or deleted, the switch settings; read it again with `listCharacters`), `startup-notice` (`StartupNotice`),
 * `character-switch-notice` (`OverlayNotice`, to the overlay only).
 */
export function onEvent<T>(name: string, handler: (payload: T) => void): Promise<UnlistenFn> {
  return listen<T>(name, (e) => handler(e.payload));
}

export function errorText(e: unknown): string {
  return typeof e === "string" ? e : e instanceof Error ? e.message : String(e);
}
