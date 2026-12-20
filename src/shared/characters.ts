// The character selection screen and its comparison table (spec 6.7), worked out from `list_characters`.
// The numbers are the ones the tabs show (the app counts them); this file only words them.

import { actLabel } from "./format";
import { agoText } from "./gear";
import type { SyncSource } from "./gear";
import type { CharacterCard, ClassArt, PobLine, RosterView } from "./types";

export interface BarView {
  label: string;
  /** "38 / 112개 찍음", or "—" when the tab shows nothing. */
  text: string;
  /** 0–100. */
  pct: number;
  aria: string;
}

/** One card on the selection screen, and the preview of the picked one. */
export interface CardView {
  id: string;
  name: string;
  art: ClassArt | null;
  /** "몽크 · 레벨 45 · 3막". */
  line: string;
  build: string;
  next: string | null;
  /** "지금 하는 캐릭터" or "마지막 플레이 어제". */
  lastLine: string;
  deaths: number | null;
  isCurrent: boolean;
  bars: BarView[];
}

export interface SelectView {
  cards: CardView[];
  preview: CardView | null;
  startLabel: "이 캐릭터로 시작" | "지금 하는 캐릭터예요";
  canStart: boolean;
}

export const UNKNOWN_NAME = "이름 모르는 캐릭터";
const NONE = "—";

export function nameOf(c: CharacterCard): string {
  return c.name ?? UNKNOWN_NAME;
}

function classText(c: CharacterCard): string {
  return c.class ?? "직업 미확인";
}

function levelText(c: CharacterCard): string {
  return c.level > 0 ? `레벨 ${c.level}` : "레벨 미확인";
}

const BARS: { label: string; unit: string; of: (n: number, t: number) => string; key: "roadmap" | "gems" | "gearFit" }[] = [
  { label: "패시브 로드맵", unit: "개", of: (n, t) => `${n} / ${t}개 찍음`, key: "roadmap" },
  { label: "스킬 젬", unit: "개", of: (n, t) => `${n} / ${t}개 갖춤`, key: "gems" },
  { label: "빌드에 맞는 장비", unit: "칸", of: (n, t) => `${n} / ${t}칸`, key: "gearFit" },
];

function bars(c: CharacterCard): BarView[] {
  return BARS.map(({ label, unit, of, key }) => {
    const pair = c[key];
    if (!pair) return { label, text: NONE, pct: 0, aria: `${label} 없음` };
    const [n, t] = pair;
    return { label, text: of(n, t), pct: t > 0 ? Math.round((n / t) * 100) : 0, aria: `${label} ${t}${unit} 중 ${n}${unit}` };
  });
}

/** "지금" for the current character, else how long ago it was last played. */
export function lastPlayedText(c: CharacterCard, current: boolean, nowMs: number): string {
  if (current) return "지금";
  return c.lastPlayed === null ? "기록 없음" : agoText(c.lastPlayed, nowMs);
}

function cardView(c: CharacterCard, current: string | null, nowMs: number): CardView {
  const isCurrent = c.id === current;
  return {
    id: c.id,
    name: nameOf(c),
    art: c.art,
    line: [classText(c), levelText(c), c.act && actLabel(c.act)].filter(Boolean).join(" · "),
    build: c.buildTitle ?? "고른 빌드 없음",
    next: c.nextTarget,
    lastLine: isCurrent ? "지금 하는 캐릭터" : `마지막 플레이 ${lastPlayedText(c, false, nowMs)}`,
    deaths: c.deathsThisStage,
    isCurrent,
    bars: bars(c),
  };
}

/** The characters on the screen: the archived ones are left out (spec 6.5). */
export function activeCharacters(roster: RosterView): CharacterCard[] {
  return roster.characters.filter((c) => !c.archived);
}

/**
 * The cards and the preview. The preview is the picked card; when `pick` is not on the screen (none yet, or the
 * character was archived meanwhile), the current character's. Picking never changes the current character.
 */
export function selectView(roster: RosterView, pick: string | null, nowMs = Date.now()): SelectView {
  const cards = activeCharacters(roster).map((c) => cardView(c, roster.current, nowMs));
  const preview = cards.find((c) => c.id === pick) ?? cards.find((c) => c.isCurrent) ?? null;
  const isCurrent = preview?.isCurrent ?? false;
  return {
    cards,
    preview,
    startLabel: isCurrent ? "지금 하는 캐릭터예요" : "이 캐릭터로 시작",
    canStart: preview !== null && !isCurrent,
  };
}

const METHOD_TEXT: Record<SyncSource, string> = {
  code: "빌드 코드로 동기화",
  file: "PoB 파일 지켜보기",
  item: "아이템 하나씩",
};

export interface CompareRow {
  label: string;
  cells: string[];
  /** For the three progress rows: each cell's bar, 0–100, or null when the cell has no numbers. */
  pct?: (number | null)[];
  /** Shown strong: the build row. */
  strong?: boolean;
}

/**
 * The 표로 비교 rows, one cell per character not archived, in spec 6.7's order. The [이 캐릭터로] row under them
 * is the screen's own.
 */
export function compareRows(roster: RosterView, nowMs = Date.now()): CompareRow[] {
  const chars = activeCharacters(roster);
  const row = (label: string, cell: (c: CharacterCard) => string): CompareRow => ({ label, cells: chars.map(cell) });
  const bar = (i: number): CompareRow => {
    const views = chars.map((c) => bars(c)[i]);
    return {
      label: BARS[i].label,
      cells: views.map((b) => b.text),
      pct: chars.map((c, j) => (c[BARS[i].key] ? views[j].pct : null)),
    };
  };
  return [
    row("직업·레벨", (c) => `${classText(c)} · ${levelText(c)}`),
    row("진행 중인 막", (c) => (c.act ? actLabel(c.act) : NONE)),
    { ...row("고른 빌드", (c) => c.buildTitle ?? "고른 빌드 없음"), strong: true },
    bar(0),
    bar(1),
    bar(2),
    row("다음 목표", (c) => c.nextTarget ?? NONE),
    row("죽은 횟수 (이번 구간)", (c) => (c.deathsThisStage === null ? NONE : `${c.deathsThisStage}번`)),
    row("장비 동기화 방법", (c) => METHOD_TEXT[c.gearMethod]),
    row("마지막 플레이", (c) => lastPlayedText(c, c.id === roster.current, nowMs)),
  ];
}

/**
 * The particle that follows `name` in "…(으)로", as coach-core `text::josa_ro`: "로" after a vowel or ㄹ, "으로" after
 * any other final consonant, "(으)로" when the last character is not a Hangul syllable.
 */
export function josaRo(name: string): "로" | "으로" | "(으)로" {
  const last = [...name].pop();
  const code = last?.codePointAt(0) ?? 0;
  if (code < 0xac00 || code > 0xd7a3) return "(으)로";
  const final = (code - 0xac00) % 28;
  return final === 0 || final === 8 ? "로" : "으로";
}

/**
 * `apply` for the newest read only: a reply that comes back after a later read was started is dropped, so a read
 * from before a switch never overwrites one from after it. A failed read changes nothing.
 */
export function newestOnly<T>(apply: (value: T) => void): (read: Promise<T>) => Promise<void> {
  let newest = 0;
  return async (read) => {
    const mine = ++newest;
    try {
      const value = await read;
      if (mine === newest) apply(value);
    } catch {
      // Keep what is shown.
    }
  };
}


function lastCode(name: string): number | null {
  const code = [...name].pop()?.codePointAt(0) ?? 0;
  return code >= 0xac00 && code <= 0xd7a3 ? (code - 0xac00) % 28 : null;
}

/** The object particle after `name`: "를" after a vowel, "을" after a final consonant, "(을)를" for anything else. */
export function josaReul(name: string): "을" | "를" | "(을)를" {
  const final = lastCode(name);
  if (final === null) return "(을)를";
  return final === 0 ? "를" : "을";
}

/**
 * The 보조창 line of a switch the player did not make (spec 6.3, 6.4 #4); `level` is the level-up the log showed, null
 * for a death line. A switch by hand has no line.
 */
export function switchLine(name: string, why: "log" | "startup", level: number | null): string {
  const to = `${name}${josaRo(name)} 바꿨어요.`;
  if (why === "startup") return `로그를 보니 마지막으로 ${withReul(name)} 했어요. ${to}`;
  const seen = level === null ? "죽음" : `레벨업(${level})`;
  return `${to} 로그에 이 캐릭터의 ${seen}이 보였어요.`;
}

/** The start-up line (spec 6.4 #5), shown only when [`shouldShowStartLine`]. */
export function startLine(name: string): string {
  return `지난번 캐릭터 ${name}${josaRo(name)} 시작했어요. 다른 캐릭터로 접속했다면 첫 레벨업 때 저절로 바뀌어요.`;
}

/** The start-up line is for two or more characters not archived: with one there is nothing to switch to. */
export function shouldShowStartLine(roster: RosterView): boolean {
  return activeCharacters(roster).length >= 2;
}

/** "몽크 Lv.45" after a name, leaving out an unknown class or level. */
export function classLevel(cls: string | null, level: number): string {
  return [cls, level > 0 && `Lv.${level}`].filter(Boolean).join(" ");
}

/** `name` with its object particle: "번개몽크를", "검을". */
export function withReul(name: string): string {
  return `${name}${josaReul(name)}`;
}

/** [{떠난 이름}(으)로 되돌리기] on the switch line. */
export function undoLabel(name: string): string {
  return `${name}${josaRo(name)} 되돌리기`;
}

/** Seconds the switch line stays (spec 6.3). */
export const SWITCH_LINE_SECONDS = 10;

/** What a 자동 전환 setting does, under its check boxes (settings › 캐릭터). */
export function autoNote(auto: boolean): string {
  return auto
    ? "다른 캐릭터로 접속하면 첫 레벨업이나 죽음 때 바뀌어요. 그 전에는 상단에서 직접 바꿔요."
    : "상단에서 직접 바꿀 때만 캐릭터가 바뀌어요. 다른 캐릭터의 레벨업 줄은 진행 기록에 쌓지 않아요.";
}

/** The PoB 칸 of a row in settings › 캐릭터 (spec 6.6). `asking` is the "이 파일이 맞나요?" question itself. */
export interface PobCell {
  kind: PobLine["state"];
  head: string;
  fileName: string | null;
  /** The link that opens the file dialog ([다른 파일]); none while asking, where the question has its own. */
  action: "바꾸기" | "파일 고르기" | "다른 파일" | null;
  /** Why the file's passive tree was not kept. */
  note: string | null;
}

const POB_ACTION: Record<PobLine["state"], PobCell["action"]> = {
  linked: "바꾸기",
  none: "파일 고르기",
  notFound: "다른 파일",
  asking: null,
};

export function pobCell(pob: PobLine): PobCell {
  return { kind: pob.state, head: pob.textKo, fileName: pob.fileName, action: POB_ACTION[pob.state], note: pob.treeKo };
}
