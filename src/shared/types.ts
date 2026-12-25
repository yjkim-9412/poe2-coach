// The shapes the Rust side sends (coach-core and src-tauri). Plan-file and settings-file parts keep
// their files' snake_case names; everything else is camelCase.

import type { SyncSource } from "./gear";

export type ActKey = { act: number } | { interlude: number } | "endgame";

export interface ResolvedTarget {
  nodeId: string;
  nameEn: string;
  nameKo: string | null;
  noteKo: string | null;
}

export interface ResolvedSupport {
  uncutLevel?: number | null;
  gameId: string;
  nameEn: string;
}

export interface ResolvedSkill {
  uncutLevel?: number | null;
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
  /** Always sent by the app; optional so plans made in tests can leave it out. */
  keyItems?: ResolvedKeyItem[];
}

/** A unique or base the build file names (its `key_items`), with the Korean name looked up. */
export interface ResolvedKeyItem {
  /** As in the plan file. */
  item: {
    slot: SlotKind;
    kind: "unique" | "base";
    ref: string;
    why_ko: string;
    /** The stage number (from 1) to look for it from; every stage when absent. */
    from_stage?: number;
    min_item_level?: number;
  };
  nameKo: string;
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
  | ({ kind: "itemResult" } & ItemCard)
  | { kind: "noItem" }
  | { kind: "error"; messageKo: string };

export type Fit = "fit" | "maybe" | "poor";

export interface ModReason {
  mod_text: string;
  reason: string;
}

/** The AI's verdict, as its JSON schema names it (snake_case). */
export interface ItemVerdict {
  swap?: { choice: "equip" | "keep" | "check"; reason: string };
  verdict: Fit;
  good_mods: ModReason[];
  /** Plain option text, with no reason. */
  weak_mods: string[];
  /** One of the listed orbs, or "없음". */
  orb: string;
  orb_reason: string;
  summary: string;
  /** Detailed mode: whether to use each orb the app counted odds for. */
  orb_calls?: OrbCall[];
}

export interface OrbCall {
  /** The orb's Korean name. */
  orb: string;
  apply: boolean;
  reason: string;
}

export type AffixKind = "prefix" | "suffix";

/** A strong pick: a key item of the build file, or two of the top three wanted modifiers near the best tier. */
export type Strong = { kind: "keyItem"; nameKo: string; whyKo: string; rollPct: number | null } | { kind: "highTier" };

/** A wanted modifier of the slot, by rank, and the item's line for it. */
export interface KeyNumber {
  labelKo: string;
  line: string | null;
  affix: AffixKind | null;
  tier: number | null;
  bestTier: number | null;
}

/** Chances are 0–1 and estimates, except a known `loseGood`. */
export interface OrbOdds {
  orbId: string;
  nameKo: string;
  /** null when the free room or the base is unknown. */
  wanted: number | null;
  highTier: number | null;
  ranks: { labelKo: string; chance: number; highTier: number; blocked: AffixKind | null }[];
  /** Chaos and annulment: the chance a wanted modifier is removed; null if unknown or not applicable. */
  loseGood: number | null;
}

/** The quick mode's orb: transmutation or augmentation. */
export interface ShortOrb {
  orbId: string;
  nameKo: string;
  apply: boolean;
  lineKo: string;
}

/** The app's own verdict (crates/coach-core/src/judge.rs). */
export interface AppEval {
  strong: Strong | null;
  fit: Fit;
  keyNumbers: KeyNumber[];
  lineKo: string;
  orbOdds: OrbOdds[];
  /** What `highTier` counts, such as "상위 등급(3~4등급)". */
  highTierKo: string;
  shortOrb: ShortOrb | null;
  notesKo: string[];
}

/** One modifier of the item as the app read it. */
export interface ReadMod {
  text: string;
  affix: AffixKind | null;
  /** From an advanced copy (Ctrl+Alt+C) only. */
  tier: number | null;
  /** The best tier of its kind at the item level. */
  bestTier: number | null;
  /** Tied to a modifier that can roll on the base. */
  known: boolean;
}

/** What the AI adds: nothing in the quick mode. `reused`: the saved answer to the same question. */
export type AiPart =
  | { state: "off" }
  | { state: "waiting" }
  | { state: "answered"; verdict: ItemVerdict; reused: boolean }
  | { state: "failed"; messageKo: string };

export interface GearDifference {
  kind: "gained" | "lost" | "changed";
  text: string;
  before: string | null;
  after: string | null;
}

export interface Equipped extends Pick<ParsedItem, "name" | "base" | "itemLevel" | "quality" | "rarity" | "corrupted"> {
  copied: boolean;
  mods: string[];
  implicits: string[];
}

export type Comparison =
  | { state: "deferred"; reason: string }
  | { state: "ready"; slot: string; savedAt: number; current: Equipped; lines: GearDifference[] };

export interface GemName {
  name: string;
  nameEn: string;
}

/** One gem to cut and equip: the skill itself (`needSkill`), or the one support in `supports` on that skill. */
export interface GemGoal {
  uncutLevel: number | null;
  name: string;
  nameEn: string;
  level: number;
  spirit: boolean;
  needSkill: boolean;
  supports: (GemName & { uncutLevel: number | null })[];
  /** The support's place among the skill's supports, from 1: it needs that many sockets. */
  hole: number | null;
  /** The support to take out for this one. */
  replaces: GemName | null;
  /** Every support of the skill at this stage, in order. */
  sockets: (GemName & { done: boolean })[];
  hint: string | null;
}

export interface GemBoard {
  level: number;
  now: GemGoal[];
  soon: GemGoal[];
  later: GemGoal | null;
}

export interface Guide {
  gemSync?: GemSync;
  gems?: GemBoard | null;
  selected?: number;
  undo?: string | null;
  warning?: string | null;
  nextKey?: string;
  doneKey?: string;
  title: string;
  now: string;
  next: string | null;
  target: string | null;
  targetOrder?: number | null;
  pinned: boolean;
  key: string;
  levelUp: boolean;
  remainingSeconds?: number | null;
}

export interface ItemCard {
  /** The overlay receives the baseline. AI gets only the matched slot's normalized data. */
  comparison?: Comparison | null;
  evalKey?: string;
  detailedKey?: string;
  referenceKey?: string;
  item: ParsedItem;
  stageTitle: string;
  app: AppEval;
  mods: ReadMod[];
  openSlots: OpenSlots;
  ai: AiPart;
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

/** One line of history/items.jsonl. Lines from before the quick mode have no `app` or `mods`. */
export interface ItemEval {
  at: string;
  evalId?: string;
  build: string | null;
  stage: string;
  item: ParsedItem;
  openSlots: OpenSlots;
  app?: AppEval;
  mods?: ReadMod[];
  /** The AI's answer; null in the quick mode, which is how a quick record is told apart. */
  verdict: ItemVerdict | null;
  /** "app" in the quick mode, else the AI tool. */
  model?: string;
}

export interface ProgressView {
  /** The character the progress belongs to: what a page that changes it (the level) passes back. */
  id: string;
  logPath: string | null;
  character: string | null;
  /** 0 while unknown. */
  level: number;
  areaId: string | null;
  act: ActKey | null;
  stage: number | null;
}

/** Why the app follows another character (spec 6.3). */
export type SwitchWhy = { kind: "log"; level: number | null } | { kind: "manual" } | { kind: "startup" };

/** `character-switched`: character ids, never names. `from` is the one left, for [되돌리기]. */
export interface CharacterSwitched {
  id: string;
  from: string | null;
  why: SwitchWhy;
}

/** `startup-notice` (spec 6.4): the app started with `current`, one of `count` characters not archived. */
export interface StartupNotice {
  current: string;
  count: number;
}

/** What the app started with, for a window that opened after its event (`takeStartupNotice`). */
export interface Startup {
  notice: StartupNotice | null;
  switched: CharacterSwitched | null;
}

/** `character-switch-notice` (spec 6.3): four seconds over the game after a switch from the log, nothing to press. */
export interface OverlayNotice {
  titleKo: string;
  bodyKo: string;
}

export type Corner = "top_right" | "middle_right" | "top_left";
export type CardMode = "overlay" | "toast";

/** As in settings.json. */
export type ItemEvalMode = "auto" | "level" | "short" | "detailed";

export interface Settings {
  language: import("./i18n").Language;
  log_path: string;
  corner: Corner;
  hotkey_eval: string;
  /** Evaluates one item in the detailed mode. */
  hotkey_eval_detailed: string;
  hotkey_toggle: string;
  hotkey_reference: string;
  hotkey_guide: string;
  guide_pinned: boolean;
  guide_on_level: boolean;
  gem_alerts: boolean;
  hotkey_gem_next: string;
  hotkey_gem_done: string;
  item_eval_mode: ItemEvalMode;
  /** Where the "level" mode turns detailed. */
  eval_level: number;
  card_mode: CardMode;
  /** Set from the chat tab. */
  chat_ai: ChatAi;
}

export interface GemSync {
  at: number | null;
  level: number | null;
  skills: number;
  links: number;
  warning: string | null;
}

/** Manual checks plus the tracked character's last imported gems. */
export interface Marks {
  gemSync?: GemSync;
  targets_done: string[];
  gems_done: string[];
  supports_done?: Record<string, string[]>;
  /** The imported tree plus the tracked character's changes from the game log. */
  character: CharacterTree | null;
  passive?: {
    imported: boolean;
    watching: boolean;
    count: number;
    latest: string | null;
    time: string | null;
    warning: string | null;
  };
}

export interface CharacterTree {
  /** Passive node ids. */
  nodes: string[];
  level: number | null;
  /** Nodes of the code the game data does not know. */
  unknown: number;
  /** When it was pasted, or when PoB saved the file it came from (Unix ms); absent for trees kept before. */
  at?: number;
}

/** "이 파일이 맞나요?": a PoB file found for a character (spec 6.6). Paths and names stay in the app. */
export interface PobProposal {
  path: string;
  fileName: string;
  /** PoB's class (English). */
  className: string;
  level: number | null;
  /** When PoB saved it, Unix seconds. */
  savedAt: number;
  /** How many other files fit too ("비슷한 파일 N개 · 바꾸기"). */
  similar: number;
}

/** The PoB file on the 내 장비 sync line. `notFound`: the confirmed file is gone ("파일을 못 찾았어요"). */
export type PobLineState = "none" | "asking" | "linked" | "notFound";

export interface PobLine {
  state: PobLineState;
  fileName: string | null;
  textKo: string;
  /** Why the confirmed file's passive tree was not kept (it does not fit the selected build, or could not be saved). */
  treeKo: string | null;
}

/** `pathTaken`/`pathTotal` are 0 for a stage without a PoB path. */
export interface StageProgress {
  targetsDone: number;
  targetsTotal: number;
  pathTaken: number;
  pathTotal: number;
}

export interface TargetProgress {
  nodeId: string;
  /** Checked by hand or in the pasted tree. */
  taken: boolean;
  /** In the pasted tree, so a check box cannot undo it. */
  inTree: boolean;
}

/** The roadmap figures both tabs show, worked out by the app (crates/coach-core/src/roadmap.rs). */
/** Later: of the current stage, from a later level. Add and keep: of a later stage. Past: of a passed stage, never marked. */
export type GemState = "done" | "now" | "later" | "add" | "keep" | "past";

export interface BoardGem extends GemName {
  gameId: string;
  uncutLevel: number | null;
  state: GemState;
  /** Its turn from 1: among what to do now (the overlay's order), or among a later stage's changes. */
  order: number | null;
  replaces: GemName | null;
}

export interface BoardSkill extends BoardGem {
  spirit: boolean;
  level: number;
  supports: BoardGem[];
}

export interface StageGems {
  skills: BoardSkill[];
  /** Skills of the stage before that this one no longer uses. */
  gone: GemName[];
}

export interface Roadmap {
  stages: StageProgress[];
  /** Every target, stage by stage in plan order. */
  targets: TargetProgress[];
  /** Taken node ids outside every stage; null without a pasted tree or without paths in the plan. */
  offPlan: string[] | null;
  /** The level the next fields are for; 0 while unknown. */
  level: number;
  currentStage: number | null;
  /** What the level-up card names at this level. */
  nextTarget: string | null;
  /** What the card will name at the next level-up; null while the level is unknown. */
  nextAtLevelUp: string | null;
  /** [equipped, all] gems of every stage, as the gem view counts them: checked, or from a level already passed. */
  gems: [number, number];
  /** The gem view's socket board, stage by stage. */
  gemStages: StageGems[];
}

/** A character's class picture: the English base class and which ascendancy picture (0 = none). */
export interface ClassArt {
  class: string;
  index: number;
}

/** A name in '로그에서 본 이름': seen in the log, neither registered nor hidden. */
export interface SeenRecord {
  name: string;
  class: string | null;
  level: number;
  /** Unix seconds. */
  at: number;
}

/**
 * One character's card and comparison column (spec 6.7). The numbers are the ones its tabs show, worked out by the
 * same functions; null where the tab would show nothing (no build, no sync, no stage for the level).
 */
export interface CharacterCard {
  id: string;
  /** null until a name is registered. */
  name: string | null;
  /** As the log wrote it. */
  class: string | null;
  art: ClassArt | null;
  /** 0 while unknown. */
  level: number;
  act: ActKey | null;
  buildTitle: string | null;
  /** The target the level-up card names at this level. */
  nextTarget: string | null;
  /** Unix seconds. */
  lastPlayed: number | null;
  archived: boolean;
  /** The selected build's file. */
  buildFile: string | null;
  /** The PoB file part of settings › 캐릭터, as the 내 장비 sync line has it. */
  pob: PobLine;
  /** [taken, all] targets: the roadmap tab's "목표 노드". */
  roadmap: [number, number] | null;
  /** [equipped, all] gems: the gem view's "젬". */
  gems: [number, number] | null;
  /** [fit, slots]: 내 장비 slots judged "△ 쓸 만해요" or better by the last sync and the build. */
  gearFit: [number, number] | null;
  /** Deaths at the levels of the build's stage for the level. */
  deathsThisStage: number | null;
  gearMethod: SyncSource;
}

/** The character selection screen and settings › 캐릭터. `characters` holds archived ones too. */
export interface RosterView {
  current: string | null;
  autoSwitch: boolean;
  toastOnSwitch: boolean;
  characters: CharacterCard[];
  seen: SeenRecord[];
  hiddenCount: number;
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

export type ChatExchange = Omit<ChatAnswer, "skips"> & { question: string };

export interface ChatIndex {
  active: number | null;
  sessions: { id: number; title: string; updatedAt: number; count: number }[];
  warning: string | null;
}

export interface ChatView {
  index: ChatIndex;
  exchanges: ChatExchange[];
}

export type ChatReply =
  | ({ kind: "answer"; index: ChatIndex } & ChatAnswer)
  | { kind: "failed"; message: string; skips: Skip[]; retryWith: Provider | null };

/** Whether the evaluation key gives the detailed evaluation now, and why. */
export interface EvalModeNow {
  detailed: boolean;
  whyKo: string;
}

/** What was found on this PC (spec 6.6); null is not found. */
export interface FoundPaths {
  log: string | null;
  pobBuilds: string | null;
  buildPlanner: string | null;
  /** The app's own agent build folder. */
  builds: string | null;
}
