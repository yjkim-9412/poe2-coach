import { tx, language } from "./i18n";
// 내 장비 (design 2026-12-20): the types the app sends for the gear tab (coach-core gear.rs, gear_view.rs,
// gear_sync.rs) and the words the tab shows for them.

import { isNoOrb, verdictOrbText } from "./format";
import type { Fit, GemSync, ItemVerdict, PobLine, Rarity } from "./types";

export type GearSlot =
  | "weapon"
  | "offhand"
  | "helmet"
  | "body"
  | "gloves"
  | "boots"
  | "amulet"
  | "ringLeft"
  | "ringRight"
  | "belt";

export type SyncSource = "code" | "file" | "item";
export type AfterSync = "app" | "ai";

export interface GearSettings {
  method: SyncSource;
  watchPath: string | null;
  watchAuto: boolean;
  nudgeLevel: boolean;
  nudgeTown: boolean;
  after: AfterSync;
}

export interface GearMod {
  text: string;
  affix: "prefix" | "suffix" | null;
  tier: number | null;
}

export interface GearItem {
  rarity: Rarity;
  name: string | null;
  base: string;
  itemClass: string | null;
  itemLevel: number | null;
  quality: number | null;
  corrupted: boolean;
  implicits: string[];
  explicits: GearMod[];
  added: string[];
  advanced: boolean;
  twoHanded: boolean;
}

export type Verdict = "key" | "fit" | "maybe" | "poor" | "twoHanded" | "empty" | "noCriteria";

export interface ModRow {
  text: string;
  sideKo: string;
  tierKo: string;
  wanted: boolean;
}

export interface Room {
  prefixUsed: number;
  prefixMax: number;
  suffixUsed: number;
  suffixMax: number;
}

export interface SlotView {
  slot: GearSlot;
  partKo: string;
  item: GearItem | null;
  nameKo: string;
  metaKo: string;
  verdict: Verdict;
  verdictKo: string;
  reasonKo: string;
  shortKo: string;
  mods: ModRow[];
  room: Room | null;
  changed: boolean;
  betterBefore: boolean;
  previousKo: string | null;
  lookForKo: string[];
  canReview: boolean;
}

export type Element = "fire" | "cold" | "lightning" | "chaos";
export type Mark = "enough" | "almost" | "short" | "urgent" | "later";

export interface ResistRow {
  element: Element;
  labelKo: string;
  shown: number;
  total: number;
  max: number;
  gapKo: string;
  mark: Mark;
  markKo: string;
}

export interface ResistTable {
  source: "pob" | "gearOnly";
  sourceKo: string;
  rows: ResistRow[];
}

export interface Priority {
  slot: GearSlot;
  partKo: string;
  textKo: string;
}

export interface GearView {
  source: SyncSource;
  /** Unix seconds. */
  syncedAt: number;
  level: number | null;
  stageKo: string | null;
  slots: SlotView[];
  flasks: string[];
  charms: string[];
  resists: ResistTable;
  priorities: Priority[];
  keyItemsKo: string | null;
}

export type SyncOutcome =
  | { kind: "first" }
  | { kind: "unchanged" }
  | { kind: "changed"; slots: GearSlot[] }
  | { kind: "failed"; reasonKo: string; hintKo: string };

export interface SyncResult {
  /** Unix seconds. */
  at: number;
  source: SyncSource;
  outcome: SyncOutcome;
}

export type NudgeWhy = { kind: "level"; gained: number } | { kind: "town" };

export interface Nudge {
  why: NudgeWhy;
  titleKo: string;
  lineKo: string;
  hintKo: string;
}

/** A slot's AI review: "stale" is a saved review of the same item under other build rules ("예전 기준"). */
export type GearReview =
  | { state: "none" }
  | { state: "saved" | "answered" | "stale"; verdict: ItemVerdict; model: string; at: string };

/** `get_gear`: everything the tab shows. */
export interface GearState {
  /** The character this gear is; settings are saved with it, and refused once another character's is in place. */
  id: string;
  gemSync?: GemSync;
  view: GearView | null;
  last: SyncResult | null;
  settings: GearSettings;
  /** "다시 동기화할 때예요", until the next sync. */
  nudge: Nudge | null;
  reviews: Partial<Record<GearSlot, GearReview>>;
  /** The level the next level reminder comes at; null when it is off or before a first sync. */
  nextNudgeLevel: number | null;
  /** The character's PoB file on the sync line (spec 6.6). */
  pob: PobLine;
}

/** The in-game toast after a sync with changes (overlay event `gear-toast`). */
export type GearToast =
  | { kind: "synced"; titleKo: string; lines: { partKo: string; shortKo: string; bad: boolean }[] }
  | { kind: "nudge"; nudge: Nudge };

/** Seconds a gear toast stays over the game. */
export const GEAR_TOAST_SECONDS = 6;

export const RARITY_COLOR: Record<Rarity, string> = {
  normal: "#C8C8C8",
  magic: "#8888FF",
  rare: "#FFFF77",
  unique: "#D2874A",
  other: "#B3AA97",
};

/** The grid area each slot takes (the paper-doll layout). */
export const SLOT_AREA: Record<GearSlot, string> = {
  weapon: "wpn",
  offhand: "off",
  helmet: "helm",
  amulet: "amu",
  body: "body",
  ringLeft: "rl",
  ringRight: "rr",
  gloves: "glv",
  belt: "belt",
  boots: "bts",
};

/** Colour class of a verdict: key, good, so-so, bad or none. */
export function verdictTone(v: Verdict): "key" | "good" | "plain" | "bad" | "none" {
  switch (v) {
    case "key":
      return "key";
    case "fit":
      return "good";
    case "maybe":
      return "plain";
    case "poor":
      return "bad";
    default:
      return "none";
  }
}

export function markTone(m: Mark): "good" | "plain" | "bad" | "none" {
  return m === "enough" ? "good" : m === "almost" ? "plain" : m === "later" ? "none" : "bad";
}

/** "방금", "5분 전", "2시간 전", "어제", "3일 전". `at` in unix seconds. */
export function agoText(at: number, nowMs = Date.now()): string {
  const s = Math.max(0, Math.floor(nowMs / 1000 - at));
  if (s < 60) return tx("time.justNow");
  if (s < 3600) return tx("time.minutesAgo", { count: Math.floor(s / 60) });
  if (s < 86400) return tx("time.hoursAgo", { count: Math.floor(s / 3600) });
  if (s < 2 * 86400) return tx("time.yesterday");
  return tx("time.daysAgo", { count: Math.floor(s / 86400) });
}

/** `은`/`는` after a Korean word, by its last syllable (as coach-core judge::particle). */
export function particle(word: string, withFinal: string, withoutFinal: string): string {
  const chars = [...word].filter((c) => !/[\s)%]/.test(c));
  const last = chars[chars.length - 1];
  if (!last) return withFinal;
  const code = last.charCodeAt(0);
  if (code >= 0xac00 && code <= 0xd7a3) return (code - 0xac00) % 28 === 0 ? withoutFinal : withFinal;
  // Numbers as read aloud: 이, 사, 오, 구 end without a final; 영, 십, 백 and the rest end with one.
  if (/[2459]/.test(last)) return withoutFinal;
  return withFinal;
}

/** `로`/`으로` after a Korean word: a word ending in ㄹ or without a final takes 로. */
export function ro(word: string): string {
  const last = word.trim().slice(-1).charCodeAt(0);
  if (last >= 0xac00 && last <= 0xd7a3 && (last - 0xac00) % 28 === 8) return "로";
  return particle(word, "으로", "로");
}

export interface SyncBar {
  tone: "busy" | "ok" | "due" | "error" | "idle";
  title: string;
  sub: string;
  button: { label: string; primary: boolean; action: "sync" | "showChanges"; disabled: boolean };
}

const syncButton = (): SyncBar["button"] => ({ label: tx("gear.syncBar.syncNow"), primary: true, action: "sync", disabled: false });
/** The sync button when something else is the main thing to do. */
const syncQuiet = (): SyncBar["button"] => ({ ...syncButton(), primary: false });

function wornCount(view: GearView): number {
  return view.slots.filter((s) => s.item).length;
}

function judgedText(changed: SlotView[]): string {
  const who = tx(changed.length === 2 ? "gear.syncBar.changedSubBoth" : changed.length > 2 ? "gear.syncBar.changedSubMany" : "gear.syncBar.changedSubAll");
  const worse = changed.filter((s) => s.betterBefore).map(({ partKo: part }) => tx("gear.syncBar.changedSubWorse", { part, particle: language() === "ko" ? particle(part, "은", "는") : "" }));
  return [who, ...worse].join(" · ");
}

/** The line at the top of the tab (SyncStates canvas): one of five states, and its one button. Once the
 * player has looked at what changed (`changesSeen`), the button syncs again. */
export function syncBar(state: GearState, syncing: boolean, nowMs = Date.now(), changesSeen = false): SyncBar {
  const { view, last, settings, nudge } = state;
  if (syncing) {
    return {
      tone: "busy",
      title: tx("gear.syncBar.busyTitle"),
      sub: settings.method === "file" ? tx("gear.syncBar.busySubFile") : tx("gear.syncBar.busySubCode"),
      button: { label: tx("gear.syncBar.syncing"), primary: true, action: "sync", disabled: true },
    };
  }
  if (last?.outcome.kind === "failed") {
    return { tone: "error", title: last.outcome.reasonKo, sub: last.outcome.hintKo, button: { ...syncButton(), label: tx("gear.syncBar.syncAgain") } };
  }
  if (!view) {
    return {
      tone: "idle",
      title: tx("gear.syncBar.idleTitle"),
      sub:
        settings.method === "file"
          ? tx("gear.syncBar.idleSubFile")
          : tx("gear.syncBar.idleSubCode"),
      button: syncButton(),
    };
  }
  const ago = agoText(view.syncedAt, nowMs);
  if (nudge) {
    const head = nudge.why.kind === "level" ? tx("gear.syncBar.dueLevelHead", { gained: nudge.why.gained }) : tx("gear.syncBar.dueDefaultHead");
    return { tone: "due", title: tx("gear.syncBar.dueTitle", { head, ago }), sub: tx("gear.syncBar.dueSub"), button: syncButton() };
  }
  // The list keeps where it came from; the verb follows what happened last.
  const did = last?.source === "item" ? tx("gear.syncBar.didSaved") : tx("gear.syncBar.didSynced");
  const outcome = last?.outcome;
  if (outcome?.kind === "changed") {
    const changed = view.slots.filter((s) => s.changed);
    const parts = changed.map((s) => s.partKo).join(", ");
    return {
      tone: "ok",
      title: tx("gear.syncBar.changedTitle", { ago, did, count: changed.length, parts }),
      sub: judgedText(changed),
      button: changesSeen ? syncQuiet() : { label: tx("gear.syncBar.showChanges"), primary: true, action: "showChanges", disabled: false },
    };
  }
  if (outcome?.kind === "unchanged") {
    return { tone: "ok", title: tx("gear.syncBar.unchangedTitle", { ago, did }), sub: tx("gear.syncBar.unchangedSub"), button: syncQuiet() };
  }
  return {
    tone: "ok",
    title: tx("gear.syncBar.firstTitle", { ago, did, count: wornCount(view) }),
    sub: tx("gear.syncBar.firstSub"),
    button: syncQuiet(),
  };
}

function fileName(path: string): string {
  return path.split(/[\\/]/).pop() ?? path;
}

/** "빌드 코드 (pob.co.kr) · 레벨 45 기준 · 장비 10곳 · 플라스크 2 · 부적 1". */
export function sourceLine(view: GearView, settings: GearSettings): string {
  const source =
    view.source === "code"
      ? tx("gear.syncBar.sourceCode")
      : view.source === "file"
        ? settings.watchPath ? tx("gear.syncBar.sourceFileNamed", { file: fileName(settings.watchPath) }) : tx("gear.syncBar.sourceFile")
        : tx("gear.syncBar.sourceItem");
  return [
    source,
    view.level != null && tx("gear.syncBar.sourceLevel", { level: view.level }),
    tx("gear.syncBar.sourceSlots", { count: wornCount(view) }),
    view.flasks.length > 0 && tx("gear.syncBar.sourceFlasks", { count: view.flasks.length }),
    view.charms.length > 0 && tx("gear.syncBar.sourceCharms", { count: view.charms.length }),
  ]
    .filter(Boolean)
    .join(" · ");
}

/** "자동 동기화: XML 파일이 바뀌면 바로". */
export function autoLine(settings: GearSettings): string {
  if (settings.method === "file" && settings.watchAuto && settings.watchPath) return tx("gear.syncBar.autoWatch");
  const nudges = [settings.nudgeLevel && tx("gear.syncBar.remindLevel"), settings.nudgeTown && tx("gear.syncBar.remindTown")].filter(Boolean);
  return nudges.length > 0 ? tx("gear.syncBar.autoReminders", { when: nudges.join(", ") }) : tx("gear.syncBar.autoNone");
}

/** The flasks and charms note under the grid. */
export function extrasLine(view: GearView): string | null {
  const parts = [
    view.flasks.length > 0 && tx("gear.syncBar.extraFlasks", { count: view.flasks.length }),
    view.charms.length > 0 && tx("gear.syncBar.extraCharms", { count: view.charms.length }),
  ].filter(Boolean);
  return parts.length > 0 ? tx("gear.syncBar.extrasNote", { parts: parts.join(" · ") }) : null;
}

export interface MethodOption {
  id: SyncSource | "account";
  title: string;
  state: string;
  text: string;
  off: boolean;
}

/** 설정 › 장비 동기화's four ways (④ cannot be built: GGG is not registering new apps). */
export const methodOptions = (): MethodOption[] => [
  {
    id: "code",
    title: tx("gear.settings.methods.code.title"),
    state: tx("gear.settings.methods.code.state"),
    text: tx("gear.settings.methods.code.text"),
    off: false,
  },
  {
    id: "file",
    title: tx("gear.settings.methods.file.title"),
    state: tx("gear.settings.methods.file.state"),
    text: tx("gear.settings.methods.file.text"),
    off: false,
  },
  {
    id: "item",
    title: tx("gear.settings.methods.item.title"),
    state: tx("gear.settings.methods.item.state"),
    text: tx("gear.settings.methods.item.text"),
    off: false,
  },
  {
    id: "account",
    title: tx("gear.settings.methods.account.title"),
    state: tx("gear.settings.methods.account.state"),
    text: tx("gear.settings.methods.account.text"),
    off: true,
  },
];

/** 지금 설정으로는: what happens with these settings, step by step. */
export function settingsSteps(settings: GearSettings, nextNudgeLevel: number | null): string[] {
  const steps: string[] = [];
  if (settings.method === "code") steps.push(tx("gear.settings.summaryCode"));
  if (settings.method === "file") {
    steps.push(
      !settings.watchPath
        ? tx("gear.settings.summaryFilePick")
        : settings.watchAuto
          ? tx("gear.settings.summaryFileAuto")
          : tx("gear.settings.summaryFileManual"),
    );
  }
  if (settings.method === "item") steps.push(tx("gear.settings.summaryItem"));
  const town = tx("gear.settings.summaryRemindTown");
  const levelPart = nextNudgeLevel != null
    ? tx(settings.nudgeTown ? "gear.settings.combinedAtLevel" : "gear.settings.summaryRemindAtLevel", {
        level: nextNudgeLevel,
        particle: language() === "ko" ? particle(String(nextNudgeLevel), "이", "가") : "",
      })
    : tx(settings.nudgeTown ? "gear.settings.combinedEvery5" : "gear.settings.summaryRemindEvery5");
  const when = settings.nudgeLevel && settings.nudgeTown
    ? tx("gear.settings.summaryRemindBoth", { levelPart, townPart: town })
    : settings.nudgeLevel ? levelPart : settings.nudgeTown ? town : null;
  steps.push(when ? tx("gear.settings.summaryRemindLine", { when }) : tx("gear.settings.summaryRemindOff"));
  steps.push(
    settings.after === "app"
      ? tx("gear.settings.summaryAfterApp")
      : tx("gear.settings.summaryAfterAi"),
  );
  return steps;
}

/** "가득 참" or "2자리 남음", as the item tab says it. */
export function roomText(used: number, max: number): string {
  return used >= max ? tx("gear.sidePanel.roomFull") : tx("gear.sidePanel.roomOpen", { count: max - used });
}

export function aiHeadline(fit: Fit): string {
  return fit === "fit" ? tx("gear.sidePanel.headline.fit") : fit === "maybe" ? tx("gear.sidePanel.headline.maybe") : tx("gear.sidePanel.headline.poor");
}

/** The AI's reasons in one paragraph: its summary, then its orb when it names one. */
export function aiWhy(v: ItemVerdict): string {
  const orb = v.orb && !isNoOrb(v.orb) ? ` ${verdictOrbText(v)}` : "";
  return `${v.summary}${orb}`;
}

/** 바꿀 때 찾을 옵션: the build's wishes this item lacks. */
export function lookForText(slot: SlotView): string {
  return slot.lookForKo.length > 0 ? slot.lookForKo.join(", ") : tx("gear.sidePanel.lookForNone");
}

/** The small line under a review. */
export function reviewFoot(review: GearReview, nowMs = Date.now()): string {
  if (review.state === "none") return tx("gear.sidePanel.footNone");
  const at = Date.parse(review.at);
  const ago = Number.isNaN(at) ? "" : agoText(Math.floor(at / 1000), nowMs);
  if (review.state === "answered") return tx("gear.sidePanel.footAnswered", { model: review.model, ago });
  if (review.state === "saved") return tx("gear.sidePanel.footSaved", { ago });
  return tx("gear.sidePanel.footStale", { ago });
}
