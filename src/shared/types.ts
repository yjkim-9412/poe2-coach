// The shapes the Rust side sends (coach-core and src-tauri). Plan-file and settings-file parts keep
// their files' snake_case names; everything else is camelCase.

export type ActKey = { act: number } | { interlude: number } | "endgame";

export interface ResolvedTarget {
  nodeId: string;
  nameEn: string;
  nameKo: string | null;
  noteKo: string | null;
}

export interface ResolvedSupport {
  gameId: string;
  nameEn: string;
}

export interface ResolvedSkill {
  gameId: string;
  nameEn: string;
  nameKo: string | null;
  fromLevel: number;
  supports: ResolvedSupport[];
  noteKo: string | null;
}

export type SlotKind =
  | "weapon"
  | "offhand"
  | "helmet"
  | "body"
  | "gloves"
  | "boots"
  | "belt"
  | "amulet"
  | "ring1"
  | "ring2";

/** As in the plan file. */
export interface SlotPlan {
  slot: SlotKind;
  base_types_ko: string[];
  wanted_mods_ko: string[];
  avoid_ko: string[];
  note_ko: string | null;
}

export interface ResolvedStage {
  titleKo: string;
  levels: [number, number];
  targets: ResolvedTarget[];
  treeNodes: string[];
  skills: ResolvedSkill[];
  slots: SlotPlan[];
  tipsKo: string[];
}

/** The plan file's header fields that the screens show. */
export interface BuildPlan {
  name: string;
  researched_by: string;
  sources: string[];
  patch: string;
  ascendancy: string;
  summary_ko: string;
  /** PoB2 build code; the same code opens in Solved Exile and PoB. */
  pob_code?: string;
}

export interface ResolvedPlan {
  plan: BuildPlan;
  ascendancyId: string;
  stages: ResolvedStage[];
}

export interface Issue {
  path: string;
  messageKo: string;
  candidates: string[];
}

export interface BuildEntry {
  file: string;
  name: string;
  errors: Issue[];
  warnings: Issue[];
}

export type Card =
  | { kind: "levelUp"; level: number; nextTarget: ResolvedTarget | null; gems: ResolvedSkill[] }
  | { kind: "actChanged"; act: ActKey; stageTitle: string | null; tips: string[] }
  /** Sent again with `advice` once the AI answers. */
  | { kind: "repeatedDeath"; areaId: string; count: number; advice?: string }
  | { kind: "itemPending" }
  /** `reused`: the saved answer to the same question, shown without asking the AI again. */
  | { kind: "itemResult"; verdict: ItemVerdict; openSlots: OpenSlots; reused: boolean }
  | { kind: "noItem" }
  | { kind: "error"; messageKo: string };

export type Fit = "fit" | "maybe" | "poor";

export interface ModReason {
  mod_text: string;
  reason: string;
}

/** The AI's verdict, as its JSON schema names it (snake_case). */
export interface ItemVerdict {
  verdict: Fit;
  good_mods: ModReason[];
  /** Plain option text, with no reason. */
  weak_mods: string[];
  /** One of the listed orbs, or "없음". */
  orb: string;
  orb_reason: string;
  summary: string;
}

/** Free affix slots; null when the copy was not advanced (Ctrl+Alt+C) or the item has no affixes to add. */
export interface OpenSlots {
  prefix: number | null;
  suffix: number | null;
  any: number | null;
}

export type Rarity = "normal" | "magic" | "rare" | "unique" | "other";

export interface ModLine {
  text: string;
  affix: "prefix" | "suffix" | null;
  tier: number | null;
}

export interface ParsedItem {
  itemClass: string;
  rarity: Rarity;
  name: string | null;
  base: string;
  itemLevel: number | null;
  quality: number | null;
  corrupted: boolean;
  implicits: string[];
  explicits: ModLine[];
  advanced: boolean;
}

/** One line of history/items.jsonl. */
export interface ItemEval {
  at: string;
  build: string | null;
  stage: string;
  item: ParsedItem;
  openSlots: OpenSlots;
  verdict: ItemVerdict;
}

export interface ProgressView {
  logPath: string | null;
  character: string | null;
  /** 0 while unknown. */
  level: number;
  areaId: string | null;
  act: ActKey | null;
  stage: number | null;
  charactersSeen: string[];
}

export type Corner = "top_right" | "middle_right" | "top_left";
export type CardMode = "overlay" | "toast";

/** As in settings.json. */
export interface Settings {
  log_path: string;
  corner: Corner;
  hotkey_eval: string;
  hotkey_toggle: string;
  card_mode: CardMode;
  character: string | null;
  selected_build: string | null;
  /** Set from the chat tab. */
  chat_ai: ChatAi;
}

/** As in state.json. */
export interface Marks {
  targets_done: string[];
  gems_done: string[];
  /** The tree of a pasted PoB code of the player's character. */
  character: CharacterTree | null;
}

export interface CharacterTree {
  /** Passive node ids. */
  nodes: string[];
  level: number | null;
  /** Nodes of the code the game data does not know. */
  unknown: number;
}

/** `pathTaken`/`pathTotal` are 0 for a stage without a PoB path. */
export interface StageProgress {
  targetsDone: number;
  targetsTotal: number;
  pathTaken: number;
  pathTotal: number;
}

export interface Roadmap {
  stages: StageProgress[];
  /** Taken nodes outside every stage; null without a pasted tree or without paths in the plan. */
  offPlan: number | null;
}

/** One line of the day's history file. */
export interface HistoryLine {
  at: string;
  /** `card` is set when `kind` is "card". */
  event: { kind: string; card?: Card };
}

/** A page the coach's answer cites. */
export interface Source {
  title: string;
  url: string;
}

export type Provider = "claude" | "codex" | "agy";
/** Who answers the chat: "auto" asks Claude, Codex, then agy. */
export type ChatAi = "auto" | Provider;
export type SignIn = "yes" | "no" | "unknown" | "notInstalled";

/** One usage limit of an AI, such as its five-hour one. */
export interface UsageWindow {
  label: string;
  usedPercent: number;
  /** Unix seconds. */
  resetsAt: number | null;
}

export interface AccountStatus {
  signIn: SignIn;
  plan: string | null;
  windows: UsageWindow[];
  /** Unix seconds. */
  checkedAt: number;
}

/** One AI on the accounts panel (src-tauri/src/account_check.rs). */
export interface AccountView {
  provider: Provider;
  label: string;
  /** `null` until the first check ends. */
  status: AccountStatus | null;
  checking: boolean;
  /** Its sign-in window is open. */
  signingIn: boolean;
}

/** Why an AI was not asked, or did not answer. */
export type Reason =
  | { kind: "notInstalled" }
  | { kind: "signedOut" }
  | { kind: "usedUp"; window: string; resetsAt: number | null }
  | { kind: "failed"; message: string };

export interface Skip {
  provider: Provider;
  reason: Reason;
}

export interface ChatAnswer {
  text: string;
  sources: Source[];
  /** Which tool answered, such as "Claude Opus 5.5". */
  model: string;
  provider: Provider;
  /** The AIs passed over before this one answered. */
  skips: Skip[];
}

export type ChatReply =
  | ({ kind: "answer" } & ChatAnswer)
  | { kind: "failed"; message: string; skips: Skip[]; retryWith: Provider | null };
