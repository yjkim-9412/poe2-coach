import { tx, displayName, language, dateLocale } from "./i18n";
import type {
  AccountView, ActKey, AffixKind, AppEval, Card, Fit, Guide, ItemCard, ItemVerdict, ModReason, OpenSlots, OrbCall, OrbOdds,
  ParsedItem, Provider, Reason, ReadMod, SlotKind, Skip, StageProgress, UsageWindow,
} from "./types";

/** How long an event card stays on the overlay. */
export const CARD_SECONDS = 8;
export const LEVEL_UP_SECONDS = 20;

export function guideTime(guide: Guide): string {
  const seconds = guide.remainingSeconds ?? (guide.levelUp ? LEVEL_UP_SECONDS : 10);
  if (guide.pinned && !guide.levelUp) return tx("time.pinned");
  return tx(guide.pinned ? "time.pinnedSeconds" : "time.seconds", { seconds });
}

export function swapLabel(choice: NonNullable<ItemVerdict["swap"]>["choice"]) {
  return tx(`verdict.swap.${choice}`);
}

/**
 * Whether the game must restart before a written `.build` shows in Build Planner (spec 4.3 #1).
 * Unknown until the game check (docs/game-checks.md); set to true if the check says so.
 */
export const BUILD_NEEDS_RESTART = false;

export type GemStatus = "done" | "next" | "later";

/**
 * `nextLevel`: the smallest planned gem level at or above `level` (see `nextGemLevel`).
 * Gems from earlier levels count as done; the ones at `nextLevel` are next.
 */
export function gemStatus(level: number, fromLevel: number, done: boolean, nextLevel: number | null): GemStatus {
  if (done || fromLevel < level) return "done";
  return fromLevel === nextLevel ? "next" : "later";
}

export function nextGemLevel(planned: number[], level: number): number | null {
  const later = planned.filter((l) => l >= level);
  return later.length ? Math.min(...later) : null;
}

export function stageProgressText(p: StageProgress): string {
  const targets = tx("build.stageProgressTargets", { done: p.targetsDone, total: p.targetsTotal });
  return p.pathTotal > 0 ? tx("build.stageProgressWithPath", { done: p.targetsDone, total: p.targetsTotal, taken: p.pathTaken, pathTotal: p.pathTotal }) : targets;
}

export function actLabel(act: ActKey): string {
  if (act === "endgame") return tx("acts.endgame");
  return "act" in act ? tx("acts.act", { act: act.act }) : tx("acts.interlude", { interlude: act.interlude });
}

export function cardTitle(card: Card): string {
  switch (card.kind) {
    case "levelUp":
      return tx("overlay.cardTitle.levelUp", { level: card.level });
    case "actChanged":
      return tx("overlay.cardTitle.actChanged", { act: actLabel(card.act) });
    case "repeatedDeath":
      return tx("overlay.cardTitle.repeatedDeath", { count: card.count });
    case "itemResult":
      return itemTitle(card);
    case "noItem":
      return tx("overlay.cardTitle.noItem");
    case "error":
      return tx("overlay.cardTitle.error");
  }
}

/** What Claude answers when no listed orb helps (coach-core prompts::NO_ORB). */
export const isNoOrb = (orb: string) => orb === "없음" || orb === "None";

export function fitLabel(fit: Fit): string {
  return tx(`verdict.fit.${fit}`);
}

/** With the rarity, as boxes per side: "접두 ■■■ 가득 참 · 접미 ■■□ 1자리 남음". */
export function openSlotsText(slots: OpenSlots, rarity?: ParsedItem["rarity"]): string {
  if (slots.prefix === null || slots.suffix === null) return tx("affix.openSlotsUnknown");
  const max = rarity === "rare" ? 3 : rarity === "magic" ? 1 : null;
  if (max === null) return tx("affix.openSlotsSimple", { prefix: slots.prefix, suffix: slots.suffix });
  const side = (label: string, free: number) =>
    `${label} ${"■".repeat(Math.max(0, max - free))}${"□".repeat(free)} ${free === 0 ? tx("affix.sideFull") : tx("affix.sideOpen", { count: free })}`;
  return `${side(sideLabel("prefix"), slots.prefix)} · ${side(sideLabel("suffix"), slots.suffix)}`;
}

/** A verdict with its mark, such as "✓ 맞음". */
export function fitMark(fit: Fit): string {
  return tx(`verdict.fitMark.${fit}`);
}

/** The quick mode's verdict, such as "✓ 쓸 만해요". */
export function quickLabel(fit: Fit): string {
  return tx(`verdict.quick.${fit}`);
}

export const strongLabel = () => tx("verdict.strong");
/** Said in the quick mode when neither transmutation nor augmentation is worth it. */
export const noShortOrb = () => tx("verdict.orb.noShortOrb");

export function modeLabel(detailed: boolean): string {
  return detailed ? tx("verdict.mode.detailed") : tx("verdict.mode.quick");
}

/** Where the odds come from, as the item and settings tabs credit it. */
export const oddsSource = () => tx("common.oddsSource");

/** The AI's answer on a card, once there is one. */
export function answerOf(card: ItemCard): ItemVerdict | null {
  return card.ai.state === "answered" ? card.ai.verdict : null;
}

/** The verdict a card or record goes by: the AI's when it answered, else the app's. Records from before the app's
 *  own verdict always have the AI's. */
export function fitOf(app: AppEval | undefined, verdict: ItemVerdict | null): Fit {
  return verdict?.verdict ?? app?.fit ?? "maybe";
}

/** What a card's title or a record's row is coloured by: a strong pick first, then waiting for the AI, then the verdict. */
export function itemTone(app: AppEval | undefined, verdict: ItemVerdict | null, waiting = false): "strong" | "waiting" | Fit {
  if (app?.strong) return "strong";
  return waiting ? "waiting" : fitOf(app, verdict);
}

function itemTitle(card: ItemCard): string {
  const verdict = answerOf(card);
  const tone = itemTone(card.app, verdict, card.ai.state === "waiting");
  if (tone === "strong") return strongLabel();
  if (tone === "waiting") return tx("overlay.cardTitle.analyzing");
  return verdict ? fitMark(tone) : quickLabel(tone);
}

/** The line under the item's name: its base when it has a name of its own, its item level, and the stage judged by. */
export function itemMeta(item: ParsedItem, stage: string): string {
  return [item.name && item.base, item.itemLevel !== null && tx("overlay.card.itemMetaLevel", { level: item.itemLevel }), tx("overlay.card.itemMetaStage", { stage })].filter(Boolean).join(" · ");
}

/** A modifier line without the roll ranges an advanced copy adds: "생명력 최대치 +15(10-19)" → "생명력 최대치 +15". */
export function withoutRanges(line: string): string {
  return line.replace(/\([+-]?\d+(?:\.\d+)?-[+-]?\d+(?:\.\d+)?\)/g, "");
}

/** A chance (0–1) as the app writes it: one decimal below 1%, else whole. */
export function pctText(p: number): string {
  const v = p * 100;
  return v > 0 && v < 1 ? v.toFixed(1) : v.toFixed(0);
}

/** Removal risk is relevant only for Chaos/Annulment. Incomplete old records may have a stale number. */
export function removalRiskUnknown(o: OrbOdds, incomplete = false): boolean {
  return (o.orbId === "chaos" || o.orbId === "annulment") && (incomplete || o.loseGood == null);
}

export function removalRiskLine(o: OrbOdds, incomplete = false): string | null {
  if (o.orbId !== "chaos" && o.orbId !== "annulment") return null;
  return incomplete || o.loseGood == null
    ? tx("verdict.orb.loseGoodUnavailable")
    : tx("verdict.orb.loseGoodChance", { pct: pctText(o.loseGood) });
}

/** An orb's odds as lines; `highTierKo` names the high tiers, such as "상위 등급(3~4등급)". */
export function oddsLines(o: OrbOdds, highTierKo: string): string[] {
  const lines: string[] = [];
  const risk = removalRiskLine(o);
  if (risk !== null) lines.push(risk);
  if (o.wanted !== null) {
    lines.push(tx("verdict.orb.wantedChance", { pct: pctText(o.wanted) }));
    // Equal at low item levels, where every tier that can roll is a high one.
    if (o.highTier && o.highTier < o.wanted) lines.push(tx("verdict.orb.highTierChance", { highTier: highTierKo, pct: pctText(o.highTier) }));
  }
  if (lines.length === 0) lines.push(tx("verdict.orb.oddsUnavailable"));
  return lines;
}

/** The orb with the best chance of a wanted modifier, the one to show while the AI decides. */
export function bestOrb(odds: OrbOdds[]): OrbOdds | null {
  return odds.reduce<OrbOdds | null>((best, o) => ((o.wanted ?? -1) > (best?.wanted ?? -1) ? o : best), null);
}

/** The AI's calls joined with the app's odds for the same orb. */
export function orbCalls(app: AppEval, verdict: ItemVerdict): { call: OrbCall; odds: OrbOdds | null }[] {
  return (verdict.orb_calls ?? []).map((call) => ({ call, odds: app.orbOdds.find((o) => o.nameKo === call.orb) ?? null }));
}

/** The AI's one orb, from answers that came without a call per orb. */
export function verdictOrbText(v: ItemVerdict): string {
  return isNoOrb(v.orb) ? noUsefulOrb() : tx(v.orb_reason ? "verdict.orb.recommendedWithReason" : "verdict.orb.recommended", { orb: v.orb, reason: v.orb_reason });
}

export const noUsefulOrb = () => tx("verdict.orb.noUsefulOrb");

export function orbCallLabel(apply: boolean): string {
  return apply ? tx("verdict.orb.applyYes") : tx("verdict.orb.applyNo");
}

export function sideLabel(affix: AffixKind | null): string {
  return affix === "prefix" ? tx("affix.prefix") : affix === "suffix" ? tx("affix.suffix") : tx("affix.unknown");
}

/** "2 / 최고 1": the tier, and the best tier at the item level. */
export function tierText(tier: number | null, best: number | null): string {
  const t = tier === null ? tx("affix.tierUnknown") : String(tier);
  return best === null ? t : tx("affix.tierValue", { tier: t, best });
}

/** The build rank a modifier fills, such as "1순위": the app's top three wanted lines. */
export function rankOf(app: AppEval, mod: ReadMod): string | null {
  const i = app.keyNumbers.findIndex((k) => k.line === mod.text);
  return i < 0 ? null : tx("affix.rank", { rank: i + 1 });
}

/** A detailed card's or record's modifier rows, as text. */
export function modRows(app: AppEval, mods: ReadMod[]) {
  return mods.map((m) => ({
    text: modText(m), side: sideLabel(m.affix), tier: tierText(m.tier, m.bestTier), rank: rankOf(app, m), known: m.known,
  }));
}

/** A modifier's text on one line; unknown ones say so. */
export function modText(mod: ReadMod): string {
  const text = mod.text.split("\n").join(" / ");
  return mod.known ? text : tx("affix.unknownMod", { text });
}

/** For a key unique: where its rolls sit in their ranges. */
export function rollText(rollPct: number): string {
  return tx("affix.rollPct", { pct: rollPct });
}

export function slotLabel(slot: SlotKind): string {
  return tx(`slots.${slot}`);
}

/** Use official names in English unless the plan supplies a non-Korean display name. */
export function nameOf(x: { nameKo: string | null; nameEn: string }): string {
  return displayName(x.nameKo, x.nameEn);
}

/** Localized history time, optionally including the month and day. */
export function timeText(at: string, date = false): string {
  const d = new Date(at);
  if (Number.isNaN(d.getTime())) return "";
  return date
    ? d.toLocaleString(dateLocale(), { month: "numeric", day: "numeric", hour: "2-digit", minute: "2-digit" })
    : d.toLocaleTimeString(dateLocale(), { hour: "2-digit", minute: "2-digit" });
}

/** Verdict options as lines to show: good ones come with a reason, weak ones as plain text. */
export function modItems(mods: (ModReason | string)[]): { text: string; reason: string | null }[] {
  return mods.map((m) => (typeof m === "string" ? { text: m, reason: null } : { text: m.mod_text, reason: m.reason }));
}

/** Local day used in history filenames, independent of the display locale. */
export function todayKey(now = new Date()): string {
  const pad = (n: number) => String(n).padStart(2, "0");
  return `${now.getFullYear()}-${pad(now.getMonth() + 1)}-${pad(now.getDate())}`;
}

const SHORT_NAMES: Record<Provider, string> = { claude: "Claude", codex: "Codex", agy: "agy" };

export function shortName(p: Provider): string {
  return SHORT_NAMES[p];
}

/** When a limit resets (unix seconds): "오후 5:10" today, "12/23 03:00" on another day. */
export function resetText(resetsAt: number, now = new Date()): string {
  const d = new Date(resetsAt * 1000);
  const two = (n: number) => String(n).padStart(2, "0");
  if (d.toDateString() === now.toDateString()) {
    return new Intl.DateTimeFormat(dateLocale(), { hour: "numeric", minute: "2-digit" }).formatToParts(d)
      .map((part) => part.type === "dayPeriod" ? tx(d.getHours() < 12 ? "time.am" : "time.pm") : part.value).join("");
  }
  if (language() === "en") return timeText(d.toISOString(), true);
  return `${d.getMonth() + 1}/${d.getDate()} ${two(d.getHours())}:${two(d.getMinutes())}`;
}

// Account checks and chat skips can outlive the language they were read in.
function usageLabel(label: string): string {
  if (label === "주간" || label === "Weekly") return tx("accounts.windows.weekly");
  return label.replace(/^(\d+)(시간|일|h|d)(?= |$)/, (_, n, unit) =>
    tx(unit === "시간" || unit === "h" ? "accounts.windows.hours" : "accounts.windows.days", { n }));
}

export function windowText(w: UsageWindow, now = new Date()): string {
  return tx(w.resetsAt === null ? "accounts.usageUsed" : "accounts.usageUsedReset", { label: usageLabel(w.label), percent: Math.round(w.usedPercent),
    time: w.resetsAt === null ? "" : resetText(w.resetsAt, now) });
}

/** The limit closest to running out. */
export function tightest(ws: UsageWindow[]): UsageWindow | null {
  return ws.reduce<UsageWindow | null>((top, w) => (top === null || w.usedPercent > top.usedPercent ? w : top), null);
}

/** An AI's sign-in, such as "로그인 필요"; "확인 중" before its first check ends. */
export function signInText(a: AccountView): string {
  if (a.status === null) return a.checking ? tx("accounts.checking") : tx("accounts.signInStatus.unknown");
  return tx(`accounts.signInStatus.${a.status.signIn}`);
}

/** One line on an AI for the chat's picker: its tightest limit when signed in, else its sign-in. */
export function accountLine(a: AccountView, now = new Date()): string {
  const w = a.status?.signIn === "yes" ? tightest(a.status.windows) : null;
  if (w === null) return signInText(a);
  return tx(w.resetsAt === null ? "accounts.usageLeft" : "accounts.usageLeftReset", { label: usageLabel(w.label), percent: 100 - Math.round(w.usedPercent),
    time: w.resetsAt === null ? "" : resetText(w.resetsAt, now) });
}

/** What an AI's status icon shows. A used-up limit counts until its reset time passes, as the app's own skip rule. */
export type AccountState = "checking" | "ok" | "usedUp" | "signIn" | "missing" | "unknown";

export function accountState(a: AccountView, now = new Date()): AccountState {
  if (a.checking) return "checking";
  const s = a.status;
  if (s === null || s.signIn === "unknown") return "unknown";
  if (s.signIn === "no") return "signIn";
  if (s.signIn === "notInstalled") return "missing";
  const nowSec = now.getTime() / 1000;
  const usedUp = s.windows.some((w) => w.usedPercent >= 100 && (w.resetsAt === null || w.resetsAt > nowSec));
  return usedUp ? "usedUp" : "ok";
}

/** How full a usage bar looks: calm, then a warning from 70%, then alarm from 90%. */
export function usageLevel(usedPercent: number): "low" | "mid" | "high" {
  return usedPercent >= 90 ? "high" : usedPercent >= 70 ? "mid" : "low";
}

export function reasonText(r: Reason, now = new Date()): string {
  switch (r.kind) {
    case "usedUp":
      return tx(r.resetsAt === null ? "accounts.reason.usedUp" : "accounts.reason.usedUpReset", {
        window: usageLabel(r.window), time: r.resetsAt === null ? "" : resetText(r.resetsAt, now),
      });
    case "signedOut":
      return tx("accounts.signInStatus.no");
    case "notInstalled":
      return tx("accounts.signInStatus.notInstalled");
    case "failed":
      return tx("accounts.reason.failed");
  }
}

/**
 * The line under an answer when other AIs were passed over, such as
 * "Claude 5시간 한도 소진(오후 5:10 풀림) → Codex가 답했어요". A missing AI is not worth a line.
 */
export function skipNote(skips: Skip[], answeredBy: Provider, now = new Date()): string | null {
  const parts = skips
    .filter((s) => s.reason.kind !== "notInstalled")
    .map((s) => `${shortName(s.provider)} ${reasonText(s.reason, now)}`);
  return parts.length ? tx("accounts.skipNote", { skips: parts.join(" · "), provider: shortName(answeredBy) }) : null;
}
