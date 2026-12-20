// The character selection screen and its comparison table (spec 6.7), worked out from `list_characters`.
// The numbers are the ones the tabs show (the app counts them); this file only words them.

import { actLabel } from "./format";
import { agoText } from "./gear";
import { language, tx } from "./i18n";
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
  startLabel: string;
  canStart: boolean;
}

const NONE = "—";

export function nameOf(c: CharacterCard): string {
  return c.name ?? tx("characters.unknownName");
}

function classText(c: CharacterCard): string {
  return c.class ?? tx("characters.classUnknown");
}

function levelText(c: CharacterCard): string {
  return c.level > 0 ? tx("characters.level", { level: c.level }) : tx("characters.levelUnknown");
}

const BARS = ["roadmap", "gems", "gearFit"] as const;

function bars(c: CharacterCard): BarView[] {
  return BARS.map((key) => {
    const label = tx(`characters.metrics.${key}Label`);
    const pair = c[key];
    if (!pair) return { label, text: NONE, pct: 0, aria: tx("characters.metrics.noneAria", { label }) };
    const [current, total] = pair;
    const unit = language() === "ko" ? (key === "gearFit" ? "칸" : "개") : "";
    return {
      label,
      text: tx(`characters.metrics.${key}Value`, { taken: current, have: current, fit: current, total }),
      pct: total > 0 ? Math.round((current / total) * 100) : 0,
      aria: tx("characters.metrics.progressAria", { label, current, total, unit }),
    };
  });
}

/** "지금" for the current character, else how long ago it was last played. */
export function lastPlayedText(c: CharacterCard, current: boolean, nowMs: number): string {
  if (current) return tx("characters.activeNow");
  return c.lastPlayed === null ? tx("characters.noRecord") : agoText(c.lastPlayed, nowMs);
}

function cardView(c: CharacterCard, current: string | null, nowMs: number): CardView {
  const isCurrent = c.id === current;
  return {
    id: c.id,
    name: nameOf(c),
    art: c.art,
    line: [classText(c), levelText(c), c.act && actLabel(c.act)].filter(Boolean).join(" · "),
    build: c.buildTitle ?? tx("characters.noBuildSelected"),
    next: c.nextTarget,
    lastLine: isCurrent ? tx("characters.activeBadge") : tx("characters.lastPlayed", { when: lastPlayedText(c, false, nowMs) }),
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
    startLabel: isCurrent ? tx("characters.currentlyActive") : tx("characters.startWithThis"),
    canStart: preview !== null && !isCurrent,
  };
}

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
      label: tx(`characters.metrics.${BARS[i]}Label`),
      cells: views.map((b) => b.text),
      pct: chars.map((c, j) => (c[BARS[i]] ? views[j].pct : null)),
    };
  };
  return [
    row(tx("characters.select.rows.classLevel"), (c) => `${classText(c)} · ${levelText(c)}`),
    row(tx("characters.select.rows.currentAct"), (c) => (c.act ? actLabel(c.act) : NONE)),
    { ...row(tx("characters.select.rows.build"), (c) => c.buildTitle ?? tx("characters.noBuildSelected")), strong: true },
    bar(0),
    bar(1),
    bar(2),
    row(tx("characters.select.rows.nextTarget"), (c) => c.nextTarget ?? NONE),
    row(tx("characters.select.rows.deathsThisStage"), (c) => (c.deathsThisStage === null ? NONE : tx("characters.select.deathsCount", { count: c.deathsThisStage }))),
    row(tx("characters.select.rows.gearSync"), (c) => tx(`characters.syncMethods.${c.gearMethod}`)),
    row(tx("characters.select.rows.lastPlayed"), (c) => lastPlayedText(c, c.id === roster.current, nowMs)),
  ];
}

/**
 * The particle that follows `name` in "…(으)로", as coach-core `text::josa_ro`: "로" after a vowel or ㄹ, "으로" after
 * any other final consonant, "(으)로" when the last character is not a Hangul syllable.
 */
export function josaRo(name: string): string {
  if (language() !== "ko") return "";
  const final = lastCode(name);
  if (final === null) return "(으)로";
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
export function josaReul(name: string): string {
  if (language() !== "ko") return "";
  const final = lastCode(name);
  if (final === null) return "(을)를";
  return final === 0 ? "를" : "을";
}

/**
 * The 보조창 line of a switch the player did not make (spec 6.3, 6.4 #4); `level` is the level-up the log showed, null
 * for a death line. A switch by hand has no line.
 */
export function switchLine(name: string, why: "log" | "startup", level: number | null): string {
  if (why === "startup") return tx("app.noticeLine.switchedStartup", { ...nameParams(name), ro: josaRo(name) });
  return tx(level === null ? "app.noticeLine.switchedDeath" : "app.noticeLine.switchedLevelUp", {
    name, level, ro: josaRo(name),
  });
}

/** The start-up line (spec 6.4 #5), shown only when [`shouldShowStartLine`]. */
export function startLine(name: string): string {
  return tx("app.noticeLine.startedWithLast", { name, ro: josaRo(name) });
}

/** The start-up line is for two or more characters not archived: with one there is nothing to switch to. */
export function shouldShowStartLine(roster: RosterView): boolean {
  return activeCharacters(roster).length >= 2;
}

/** "몽크 Lv.45" after a name, leaving out an unknown class or level. */
export function classLevel(cls: string | null, level: number): string {
  return [cls, level > 0 && (language() === "ko" ? `Lv.${level}` : tx("characters.level", { level }))].filter(Boolean).join(" ");
}

export function nameParams(name: string) {
  return { name, reul: josaReul(name) };
}

/** `name` with its object particle: "번개몽크를", "검을". */
export function withReul(name: string): string {
  return language() === "ko" ? `${name}${josaReul(name)}` : name;
}

/** [{떠난 이름}(으)로 되돌리기] on the switch line. */
export function undoLabel(name: string): string {
  return tx("app.noticeLine.switchBack", { name, josa: josaRo(name) });
}

/** Seconds the switch line stays (spec 6.3). */
export const SWITCH_LINE_SECONDS = 10;

/** What a 자동 전환 setting does, under its check boxes (settings › 캐릭터). */
export function autoNote(auto: boolean): string {
  return tx(auto ? "characters.settings.autoSwitchNoteOn" : "characters.settings.autoSwitchNoteOff");
}

/** The PoB 칸 of a row in settings › 캐릭터 (spec 6.6). `asking` is the "이 파일이 맞나요?" question itself. */
export interface PobCell {
  kind: PobLine["state"];
  head: string;
  fileName: string | null;
  /** The link that opens the file dialog ([다른 파일]); none while asking, where the question has its own. */
  action: string | null;
  /** Why the file's passive tree was not kept. */
  note: string | null;
}

export function pobCell(pob: PobLine): PobCell {
  const action = pob.state === "asking" ? null : tx(`characters.pob.cellActions.${pob.state}`);
  return { kind: pob.state, head: pob.textKo, fileName: pob.fileName, action, note: pob.treeKo };
}
