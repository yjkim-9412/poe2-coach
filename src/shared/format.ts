import type {
  AccountView, ActKey, AffixKind, AppEval, Card, Fit, Guide, ItemCard, ItemVerdict, ModReason, OpenSlots, OrbCall, OrbOdds,
  ParsedItem, Provider, Reason, ReadMod, SignIn, SlotKind, Skip, StageProgress, UsageWindow,
} from "./types";

/** How long an event card stays on the overlay. */
export const CARD_SECONDS = 8;
export const LEVEL_UP_SECONDS = 20;

export function guideTime(guide: Guide): string {
  const seconds = guide.remainingSeconds ?? (guide.levelUp ? LEVEL_UP_SECONDS : 10);
  if (guide.pinned && !guide.levelUp) return "고정";
  return (guide.pinned ? "고정 · " : "") + seconds + "초";
}

export const SWAP_LABEL = { equip: "교체 추천", keep: "기준 유지", check: "판단 보류" };

/**
 * Whether the game must restart before a written `.build` shows in Build Planner (spec 4.3 #1).
 * Unknown until the game check (docs/game-checks.md); set to true if the check says so.
 */
export const BUILD_NEEDS_RESTART = false;

export type GemStatus = "완료" | "다음" | "예정";

/**
 * `nextLevel`: the smallest planned gem level at or above `level` (see `nextGemLevel`).
 * Gems from earlier levels count as done; the ones at `nextLevel` are next.
 */
export function gemStatus(level: number, fromLevel: number, done: boolean, nextLevel: number | null): GemStatus {
  if (done || fromLevel < level) return "완료";
  return fromLevel === nextLevel ? "다음" : "예정";
}

export function nextGemLevel(planned: number[], level: number): number | null {
  const later = planned.filter((l) => l >= level);
  return later.length ? Math.min(...later) : null;
}

export function stageProgressText(p: StageProgress): string {
  const targets = `목표 ${p.targetsDone}/${p.targetsTotal}`;
  return p.pathTotal > 0 ? `${targets} · 경로 ${p.pathTaken}/${p.pathTotal}` : targets;
}

export function actLabel(act: ActKey): string {
  if (act === "endgame") return "엔드게임";
  return "act" in act ? `${act.act}막` : `막간 ${act.interlude}`;
}

export function cardTitle(card: Card): string {
  switch (card.kind) {
    case "levelUp":
      return `레벨 ${card.level}`;
    case "actChanged":
      return `${actLabel(card.act)} 시작`;
    case "repeatedDeath":
      return `같은 지역에서 ${card.count}번째 사망`;
    case "itemResult":
      return itemTitle(card);
    case "noItem":
      return "복사된 아이템이 없어요";
    case "error":
      return "코치가 답하지 못했어요";
  }
}

/** What Claude answers when no listed orb helps (coach-core prompts::NO_ORB). */
export const NO_ORB = "없음";

const FIT_LABELS: Record<Fit, string> = { fit: "맞음", maybe: "애매함", poor: "안 맞음" };

export function fitLabel(fit: Fit): string {
  return FIT_LABELS[fit];
}

/** With the rarity, as boxes per side: "접두 ■■■ 가득 참 · 접미 ■■□ 1자리 남음". */
export function openSlotsText(slots: OpenSlots, rarity?: ParsedItem["rarity"]): string {
  if (slots.prefix === null || slots.suffix === null) return "빈 옵션 자리: 확인 불가 (Ctrl+Alt+C로 다시 복사해 보세요.)";
  const max = rarity === "rare" ? 3 : rarity === "magic" ? 1 : null;
  if (max === null) return `접두 ${slots.prefix}자리 · 접미 ${slots.suffix}자리 남음`;
  const side = (label: string, free: number) =>
    `${label} ${"■".repeat(Math.max(0, max - free))}${"□".repeat(free)} ${free === 0 ? "가득 참" : `${free}자리 남음`}`;
  return `${side(sideLabel("prefix"), slots.prefix)} · ${side(sideLabel("suffix"), slots.suffix)}`;
}

const FIT_MARKS: Record<Fit, string> = { fit: "✓", maybe: "△", poor: "✕" };
const QUICK_LABELS: Record<Fit, string> = { fit: "쓸 만해요", maybe: "애매해요", poor: "패스해요" };

/** A verdict with its mark, such as "✓ 맞음". */
export function fitMark(fit: Fit): string {
  return `${FIT_MARKS[fit]} ${fitLabel(fit)}`;
}

/** The quick mode's verdict, such as "✓ 쓸 만해요". */
export function quickLabel(fit: Fit): string {
  return `${FIT_MARKS[fit]} ${QUICK_LABELS[fit]}`;
}

export const STRONG_LABEL = "★ 강력 추천";
/** Said in the quick mode when neither transmutation nor augmentation is worth it. */
export const NO_SHORT_ORB = "추천할 기초 오브가 없어요.";

export function modeLabel(detailed: boolean): string {
  return detailed ? "상세 평가" : "빠른 평가";
}

/** Where the odds come from, as the item and settings tabs credit it. */
export const ODDS_SOURCE = "poe2db.tw 커뮤니티 가중치(Krakenbul 추정, CC BY-NC-SA 3.0)";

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
  if (tone === "strong") return STRONG_LABEL;
  if (tone === "waiting") return "AI 분석 중…";
  return verdict ? fitMark(tone) : quickLabel(tone);
}

/** The line under the item's name: its base when it has a name of its own, its item level, and the stage judged by. */
export function itemMeta(item: ParsedItem, stage: string): string {
  return [item.name && item.base, item.itemLevel !== null && `아이템 레벨 ${item.itemLevel}`, `${stage} 기준`].filter(Boolean).join(" · ");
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

/** An orb's odds as lines; `highTierKo` names the high tiers, such as "상위 등급(3~4등급)". */
export function oddsLines(o: OrbOdds, highTierKo: string): string[] {
  const lines: string[] = [];
  if (o.loseGood !== null) lines.push(`좋은 옵션이 제거될 확률 ${pctText(o.loseGood)}%`);
  if (o.wanted !== null) {
    lines.push(`원하는 옵션이 붙을 확률 ${pctText(o.wanted)}% (추정)`);
    // Equal at low item levels, where every tier that can roll is a high one.
    if (o.highTier && o.highTier < o.wanted) lines.push(`${highTierKo}으로 붙을 확률 ${pctText(o.highTier)}% (추정)`);
  }
  if (lines.length === 0) lines.push("남은 자리를 확인할 수 없어 확률을 계산하지 못했어요.");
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
  return v.orb === NO_ORB ? NO_USEFUL_ORB : `추천 오브: ${v.orb}${v.orb_reason ? ` — ${v.orb_reason}` : ""}`;
}

export const NO_USEFUL_ORB = "쓸 만한 오브가 없어요.";

export function orbCallLabel(apply: boolean): string {
  return apply ? "✓ 사용 추천" : "✕ 사용 비추천";
}

export function sideLabel(affix: AffixKind | null): string {
  return affix === "prefix" ? "접두" : affix === "suffix" ? "접미" : "확인 불가";
}

/** "2 / 최고 1": the tier, and the best tier at the item level. */
export function tierText(tier: number | null, best: number | null): string {
  const t = tier === null ? "확인 불가" : String(tier);
  return best === null ? t : `${t} / 최고 ${best}`;
}

/** The build rank a modifier fills, such as "1순위": the app's top three wanted lines. */
export function rankOf(app: AppEval, mod: ReadMod): string | null {
  const i = app.keyNumbers.findIndex((k) => k.line === mod.text);
  return i < 0 ? null : `${i + 1}순위`;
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
  return mod.known ? text : `확인되지 않은 옵션: ${text}`;
}

/** For a key unique: where its rolls sit in their ranges. */
export function rollText(rollPct: number): string {
  return `옵션 수치가 범위 안에서 ${rollPct}% 위치예요. (100%가 최고)`;
}

const SLOT_LABELS: Record<SlotKind, string> = {
  weapon: "무기",
  offhand: "보조 무기",
  helmet: "투구",
  body: "갑옷",
  gloves: "장갑",
  boots: "장화",
  belt: "허리띠",
  amulet: "목걸이",
  ring1: "반지 1",
  ring2: "반지 2",
};

export function slotLabel(slot: SlotKind): string {
  return SLOT_LABELS[slot];
}

/** The plan's Korean name when it has one, else the English name. */
export function nameOf(x: { nameKo: string | null; nameEn: string }): string {
  return x.nameKo ?? x.nameEn;
}

/** Today's date in local time as `YYYY-MM-DD`, as the history files are named. */
/** A history time as the Korean clock shows it, such as "오후 03:12"; with `date`, the day too. */
export function timeText(at: string, date = false): string {
  const d = new Date(at);
  if (Number.isNaN(d.getTime())) return "";
  return date
    ? d.toLocaleString("ko-KR", { month: "numeric", day: "numeric", hour: "2-digit", minute: "2-digit" })
    : d.toLocaleTimeString("ko-KR", { hour: "2-digit", minute: "2-digit" });
}

/** Verdict options as lines to show: good ones come with a reason, weak ones as plain text. */
export function modItems(mods: (ModReason | string)[]): { text: string; reason: string | null }[] {
  return mods.map((m) => (typeof m === "string" ? { text: m, reason: null } : { text: m.mod_text, reason: m.reason }));
}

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
    const hour = d.getHours() % 12 || 12;
    return `${d.getHours() < 12 ? "오전" : "오후"} ${hour}:${two(d.getMinutes())}`;
  }
  return `${d.getMonth() + 1}/${d.getDate()} ${two(d.getHours())}:${two(d.getMinutes())}`;
}

export function windowText(w: UsageWindow, now = new Date()): string {
  const used = `${w.label} ${Math.round(w.usedPercent)}% 사용`;
  return w.resetsAt === null ? used : `${used} · ${resetText(w.resetsAt, now)} 초기화`;
}

/** The limit closest to running out. */
export function tightest(ws: UsageWindow[]): UsageWindow | null {
  return ws.reduce<UsageWindow | null>((top, w) => (top === null || w.usedPercent > top.usedPercent ? w : top), null);
}

const SIGN_IN_TEXT: Record<SignIn, string> = {
  yes: "로그인됨",
  no: "로그인 필요",
  unknown: "확인 못 함",
  notInstalled: "설치 안 됨",
};

/** An AI's sign-in, such as "로그인 필요"; "확인 중" before its first check ends. */
export function signInText(a: AccountView): string {
  if (a.status === null) return a.checking ? "확인 중" : SIGN_IN_TEXT.unknown;
  return SIGN_IN_TEXT[a.status.signIn];
}

/** One line on an AI for the chat's picker: its tightest limit when signed in, else its sign-in. */
export function accountLine(a: AccountView, now = new Date()): string {
  const w = a.status?.signIn === "yes" ? tightest(a.status.windows) : null;
  if (w === null) return signInText(a);
  const left = `${w.label} ${100 - Math.round(w.usedPercent)}% 남음`;
  return w.resetsAt === null ? left : `${left} · ${resetText(w.resetsAt, now)} 초기화`;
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
      return r.resetsAt === null ? `${r.window} 한도 소진` : `${r.window} 한도 소진(${resetText(r.resetsAt, now)} 풀림)`;
    case "signedOut":
      return SIGN_IN_TEXT.no;
    case "notInstalled":
      return SIGN_IN_TEXT.notInstalled;
    case "failed":
      return "응답 실패";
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
  return parts.length ? `${parts.join(" · ")} → ${shortName(answeredBy)}가 답했어요` : null;
}
