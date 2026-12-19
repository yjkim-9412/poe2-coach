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
  | { kind: "repeatedDeath"; areaId: string; count: number };

export interface ProgressView {
  logFound: boolean;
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
}

/** As in state.json. */
export interface Marks {
  targets_done: string[];
  gems_done: string[];
}

/** One line of the day's history file. */
export interface HistoryLine {
  at: string;
  /** `card` is set when `kind` is "card". */
  event: { kind: string; card?: Card };
}
