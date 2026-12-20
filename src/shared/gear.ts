// 내 장비 (design 2026-12-20): the types the app sends for the gear tab (coach-core gear.rs, gear_view.rs,
// gear_sync.rs) and the words the tab shows for them.

import { NO_ORB, verdictOrbText } from "./format";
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
  if (s < 60) return "방금";
  if (s < 3600) return `${Math.floor(s / 60)}분 전`;
  if (s < 86400) return `${Math.floor(s / 3600)}시간 전`;
  if (s < 2 * 86400) return "어제";
  return `${Math.floor(s / 86400)}일 전`;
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

const SYNC: SyncBar["button"] = { label: "지금 동기화", primary: true, action: "sync", disabled: false };
/** The sync button when something else is the main thing to do. */
const SYNC_QUIET: SyncBar["button"] = { ...SYNC, primary: false };

function wornCount(view: GearView): number {
  return view.slots.filter((s) => s.item).length;
}

function judgedText(changed: SlotView[]): string {
  const who = changed.length === 2 ? "둘 다 " : changed.length > 2 ? "모두 " : "";
  const worse = changed.filter((s) => s.betterBefore).map((s) => `${s.partKo}${particle(s.partKo, "은", "는")} 이전 것이 더 나아요`);
  return [`${who}앱이 바로 판단했어요`, ...worse].join(" · ");
}

/** The line at the top of the tab (SyncStates canvas): one of five states, and its one button. Once the
 * player has looked at what changed (`changesSeen`), the button syncs again. */
export function syncBar(state: GearState, syncing: boolean, nowMs = Date.now(), changesSeen = false): SyncBar {
  const { view, last, settings, nudge } = state;
  if (syncing) {
    return {
      tone: "busy",
      title: "동기화하는 중이에요…",
      sub: settings.method === "file" ? "XML 파일을 읽고 있어요" : "클립보드의 빌드 코드를 읽고 있어요",
      button: { label: "동기화 중…", primary: true, action: "sync", disabled: true },
    };
  }
  if (last?.outcome.kind === "failed") {
    return { tone: "error", title: last.outcome.reasonKo, sub: last.outcome.hintKo, button: { ...SYNC, label: "다시 동기화" } };
  }
  if (!view) {
    return {
      tone: "idle",
      title: "아직 동기화하지 않았어요",
      sub:
        settings.method === "file"
          ? "설정 › 장비 동기화에서 지켜볼 XML 파일을 골라 주세요"
          : "pob.co.kr에서 '코드 복사'를 누른 뒤 '지금 동기화'를 눌러요",
      button: SYNC,
    };
  }
  const ago = agoText(view.syncedAt, nowMs);
  if (nudge) {
    const head = nudge.why.kind === "level" ? `레벨이 ${nudge.why.gained} 올랐어요` : "다시 동기화할 때예요";
    return { tone: "due", title: `${head} · ${ago} 동기화`, sub: "장비를 바꿨다면 다시 동기화해 주세요", button: SYNC };
  }
  // The list keeps where it came from; the verb follows what happened last.
  const did = last?.source === "item" ? "저장했어요" : "동기화했어요";
  const outcome = last?.outcome;
  if (outcome?.kind === "changed") {
    const changed = view.slots.filter((s) => s.changed);
    const parts = changed.map((s) => s.partKo).join(", ");
    return {
      tone: "ok",
      title: `${ago} ${did} · 바뀐 장비 ${changed.length}개 (${parts})`,
      sub: judgedText(changed),
      button: changesSeen ? SYNC_QUIET : { label: "바뀐 것 보기", primary: true, action: "showChanges", disabled: false },
    };
  }
  if (outcome?.kind === "unchanged") {
    return { tone: "ok", title: `${ago} ${did} · 바뀐 장비 없음`, sub: "AI를 부르지 않았어요", button: SYNC_QUIET };
  }
  return {
    tone: "ok",
    title: `${ago} ${did} · 장비 ${wornCount(view)}곳을 가져왔어요`,
    sub: "앱이 바로 판단했어요 · 자세한 리뷰는 장비마다 버튼으로",
    button: SYNC_QUIET,
  };
}

function fileName(path: string): string {
  return path.split(/[\\/]/).pop() ?? path;
}

/** "빌드 코드 (pob.co.kr) · 레벨 45 기준 · 장비 10곳 · 플라스크 2 · 부적 1". */
export function sourceLine(view: GearView, settings: GearSettings): string {
  const source =
    view.source === "code"
      ? "빌드 코드 (pob.co.kr)"
      : view.source === "file"
        ? `XML 파일${settings.watchPath ? ` (${fileName(settings.watchPath)})` : ""}`
        : "아이템 평가에서 저장";
  return [
    source,
    view.level != null && `레벨 ${view.level} 기준`,
    `장비 ${wornCount(view)}곳`,
    view.flasks.length > 0 && `플라스크 ${view.flasks.length}`,
    view.charms.length > 0 && `부적 ${view.charms.length}`,
  ]
    .filter(Boolean)
    .join(" · ");
}

/** "자동 동기화: XML 파일이 바뀌면 바로". */
export function autoLine(settings: GearSettings): string {
  if (settings.method === "file" && settings.watchAuto && settings.watchPath) return "자동 동기화: XML 파일이 바뀌면 바로";
  const nudges = [settings.nudgeLevel && "레벨 5마다", settings.nudgeTown && "마을·은신처에서"].filter(Boolean);
  return nudges.length > 0 ? `자동 동기화: 없음 · ${nudges.join(", ")} 알려 드려요` : "자동 동기화: 없음";
}

/** The flasks and charms note under the grid. */
export function extrasLine(view: GearView): string | null {
  const parts = [view.flasks.length > 0 && `플라스크 ${view.flasks.length}개`, view.charms.length > 0 && `부적 ${view.charms.length}개`].filter(Boolean);
  return parts.length > 0 ? `${parts.join(" · ")}는 목록에만 있고 판단하지 않아요` : null;
}

export interface MethodOption {
  id: SyncSource | "account";
  title: string;
  state: string;
  text: string;
  off: boolean;
}

/** 설정 › 장비 동기화's four ways (④ cannot be built: GGG is not registering new apps). */
export const METHODS: MethodOption[] = [
  {
    id: "code",
    title: "① 빌드 코드로 동기화",
    state: "✓ 지금 가능 · 추천",
    text: "pob.co.kr(확장 설치 후 카카오 로그인)에서 내 캐릭터를 불러와 빌드 코드를 복사한 뒤, 내 장비 탭의 '지금 동기화'를 누르세요. 앱은 그때 클립보드를 한 번만 읽어요.",
    off: false,
  },
  {
    id: "file",
    title: "② XML 파일 지켜보기",
    state: "✓ 지금 가능 · 자동",
    text: "고른 .xml 파일이 바뀌면 바로 다시 읽어요. Path of Building에서 저장만 하면 돼요.",
    off: false,
  },
  {
    id: "item",
    title: "③ 아이템 하나씩",
    state: "✓ 지금 가능",
    text: "게임에서 F2로 평가한 아이템을 아이템 평가 탭에서 '내 장비로 저장'해요. 부위는 앱이 아이템 종류로 정해요.",
    off: false,
  },
  {
    id: "account",
    title: "④ 카카오 계정 연결",
    state: "✕ 지금은 못 만들어요",
    text: "공식 API로 10분마다 저절로 동기화하는 방법이에요. GGG가 지금 새 앱 등록을 받지 않아서 만들 수 없어요. 등록이 다시 열리면 붙여요.",
    off: true,
  },
];

/** 지금 설정으로는: what happens with these settings, step by step. */
export function settingsSteps(settings: GearSettings, nextNudgeLevel: number | null): string[] {
  const steps: string[] = [];
  if (settings.method === "code") steps.push("pob.co.kr에서 내 캐릭터 코드를 복사하고, 내 장비 탭에서 '지금 동기화'를 눌러요.");
  if (settings.method === "file") {
    steps.push(
      !settings.watchPath
        ? "지켜볼 XML 파일을 먼저 골라 주세요."
        : settings.watchAuto
          ? "고른 XML 파일이 저장될 때마다 앱이 저절로 다시 읽어요."
          : "고른 XML 파일을 '지금 동기화'를 누를 때만 읽어요.",
    );
  }
  if (settings.method === "item") steps.push("F2로 평가한 아이템을 아이템 평가 탭에서 하나씩 내 장비로 저장해요.");
  const town = "마을·은신처에 들어가면";
  const next = nextNudgeLevel != null ? `레벨 ${nextNudgeLevel}${particle(String(nextNudgeLevel), "이", "가")} 되` : null;
  const levelOnly = next ? `${next}면` : "레벨이 5 오를 때마다";
  const both = `${next ?? "레벨이 5 오르"}거나 ${town}`;
  const when = settings.nudgeLevel ? (settings.nudgeTown ? both : levelOnly) : settings.nudgeTown ? town : null;
  steps.push(when ? `${when} '다시 동기화할 때예요'라고 알려 드려요.` : "다시 동기화하라는 알림은 보내지 않아요.");
  steps.push(
    settings.after === "app"
      ? "동기화 뒤 바뀐 장비는 앱이 바로 판단하고, AI 리뷰는 누른 장비만 받아요."
      : "동기화 뒤 바뀐 장비마다 AI 리뷰까지 받아요.",
  );
  return steps;
}

/** "가득 참" or "2자리 남음", as the item tab says it. */
export function roomText(used: number, max: number): string {
  return used >= max ? "가득 참" : `${max - used}자리 남음`;
}

export function aiHeadline(fit: Fit): string {
  return fit === "fit" ? "✓ 맞아요" : fit === "maybe" ? "△ 애매해요" : "✕ 바꾸세요";
}

/** The AI's reasons in one paragraph: its summary, then its orb when it names one. */
export function aiWhy(v: ItemVerdict): string {
  const orb = v.orb && v.orb !== NO_ORB ? ` ${verdictOrbText(v)}` : "";
  return `${v.summary}${orb}`;
}

/** 바꿀 때 찾을 옵션: the build's wishes this item lacks. */
export function lookForText(slot: SlotView): string {
  return slot.lookForKo.length > 0 ? slot.lookForKo.join(", ") : "없음 — 이 장비를 유지하세요";
}

/** The small line under a review. */
export function reviewFoot(review: GearReview, nowMs = Date.now()): string {
  if (review.state === "none") return "10초 안팎 · 이 아이템은 아직 저장된 리뷰가 없어요";
  const at = Date.parse(review.at);
  const ago = Number.isNaN(at) ? "" : agoText(Math.floor(at / 1000), nowMs);
  if (review.state === "answered") return `판단: ${review.model} · ${ago} · 다음에 이 아이템을 보면 저장된 리뷰를 보여 드려요`;
  if (review.state === "saved") return `저장된 리뷰 · ${ago} · 같은 아이템이라 AI를 다시 부르지 않았어요`;
  return `예전 기준 · ${ago} · 빌드나 단계가 바뀌기 전의 리뷰예요`;
}
