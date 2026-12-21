import { useEffect, useSyncExternalStore } from "react";
import { api, onEvent } from "./api";
import catalog from "./locales/en.json";
import ko from "./locales/ko.json";

export type Language = "ko" | "en";
// Korean has separate counted nouns and verb endings in combined reminders.
// The English catalog uses the same forms in both contexts.
const en = {
  ...catalog,
  "gear.syncBar.extraFlasks": catalog["gear.syncBar.sourceFlasks"],
  "gear.syncBar.extraCharms": catalog["gear.syncBar.sourceCharms"],
  "gear.settings.combinedAtLevel": catalog["gear.settings.summaryRemindAtLevel"],
  "gear.settings.combinedEvery5": catalog["gear.settings.summaryRemindEvery5"],
};
type Key = Exclude<keyof typeof en, "chat.examples">;
type Params = Record<string, string | number | null | undefined>;

const dictionaries: Record<Language, typeof en> = { ko, en };
// Tauri provides this synchronously. The language event and settings read below
// still cover a change during startup or a WebView reload.
const initial = (globalThis as { __POE2_COACH_LANG__?: Language }).__POE2_COACH_LANG__;
let active: Language = initial === "en" ? "en" : "ko";
const listeners = new Set<() => void>();
export const language = () => active;
export const dateLocale = () => dictionaries[active]["meta.dateLocale"];
export const examples = () => dictionaries[active]["chat.examples"];

export function displayName(override: string | null | undefined, official: string) {
  return active === "en" && /[가-힣ㄱ-ㅎㅏ-ㅣ]/.test(override ?? "") ? official : override ?? official;
}

// The catalog uses named fields and English cardinal one/other. Substitute once
// so a brace in a player name or an AI reply never becomes another placeholder.
export function tx(key: Key, params: Params = {}): string {
  return dictionaries[active][key].replace(
    /\{(\w+)(?:, plural, one \{([^{}]*)\} other \{([^{}]*)\})?\}/g,
    (_, field: string, one: string | undefined, other: string) => {
      const value = params[field] ?? "";
      return one === undefined ? String(value) : (value === 1 ? one : other).replaceAll("#", String(value));
    },
  );
}

export function applyLanguage(lang: Language) {
  if (active === lang) return;
  active = lang;
  listeners.forEach((notify) => notify());
}

function subscribe(notify: () => void) {
  listeners.add(notify);
  return () => { listeners.delete(notify); };
}

export const useLanguage = () => useSyncExternalStore(subscribe, language, language);

type CoachWindow = "companion" | "overlay";

/** Listen before reading settings. A pending startup read must never undo a live switch. */
export function bindWindowLanguage(window: CoachWindow) {
  const setMetadata = () => {
    document.documentElement.lang = language();
    document.title = tx(window === "companion" ? "meta.companionTitle" : "meta.overlayTitle");
  };
  setMetadata();
  const unsubscribe = subscribe(setMetadata);
  let live = true;
  let changed = false;
  const stop = onEvent<Language>("language-changed", (next) => {
    changed = true;
    if (live) applyLanguage(next);
  }).catch((error) => {
    console.error(error);
    return undefined;
  });
  void stop.then(async () => {
    if (!live || changed) return;
    const settings = await api.getSettings();
    if (live && !changed) applyLanguage(settings.language ?? "ko");
  }).catch(console.error);
  return () => {
    live = false;
    unsubscribe();
    void stop.then((off) => off?.());
  };
}

export function useWindowLanguage(window: CoachWindow) {
  useEffect(() => bindWindowLanguage(window), [window]);
  return useLanguage();
}
