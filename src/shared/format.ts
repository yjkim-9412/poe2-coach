import type {
  AccountView, ActKey, Card, Fit, Marks, ModReason, OpenSlots, Provider, Reason, SignIn, SlotKind, Skip, StageProgress, UsageWindow,
} from "./types";

/** How long an event card stays on the overlay. */
export const CARD_SECONDS = 8;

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

/** Checked by hand, or in the pasted character tree (as `Marks::target_done` in Rust). */
export function targetTaken(marks: Marks, nodeId: string): boolean {
  return marks.targets_done.includes(nodeId) || (marks.character?.nodes.includes(nodeId) ?? false);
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
    case "itemPending":
      return "아이템 평가 중";
    case "itemResult":
      return `아이템 평가: ${fitLabel(card.verdict.verdict)}`;
    case "noItem":
      return "복사된 아이템이 없어요";
    case "error":
      return "코치가 답하지 못했어요";
  }
}

/** What Claude answers when no listed orb helps (coach-core prompts::NO_ORB). */
export const NO_ORB = "없음";

const FIT_LABELS: Record<Fit, string> = { fit: "맞음", maybe: "애매", poor: "안 맞음" };

export function fitLabel(fit: Fit): string {
  return FIT_LABELS[fit];
}

export function openSlotsText(slots: OpenSlots): string {
  if (slots.prefix === null || slots.suffix === null) return "빈 칸: 모름 (Ctrl+Alt+C로 복사하면 보여요)";
  return `빈 접두어 ${slots.prefix} · 빈 접미어 ${slots.suffix}`;
}

const SLOT_LABELS: Record<SlotKind, string> = {
  weapon: "무기",
  offhand: "보조 무기",
  helmet: "투구",
  body: "갑옷",
  gloves: "장갑",
  boots: "신발",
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
