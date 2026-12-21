import { renderToStaticMarkup } from "react-dom/server";
import { afterEach, expect, it, vi } from "vitest";
import catalog from "../../docs/i18n/locales/frontend.en.json";
import characters from "../../docs/i18n/locales/multi-character.frontend.en.json";
import { CharacterSelect } from "../companion/CharacterSelect";
import { App } from "../companion/App";
import { Card } from "../overlay/Card";
import { nameOf, reasonText, resetText, skipNote, timeText, verdictOrbText, windowText } from "./format";
import { aiWhy } from "./gear";
import * as bridge from "./api";
import { applyLanguage, bindWindowLanguage, dateLocale, language, tx } from "./i18n";
import en from "./locales/en.json";
import ko from "./locales/ko.json";
import type { ItemVerdict, Settings } from "./types";

afterEach(() => {
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
  applyLanguage("ko");
});

it("bundles the authored English catalog verbatim with a Korean counterpart for each key", () => {
  const flat: Record<string, unknown> = {};
  function flatten(input: object, prefix = "") {
    for (const [key, value] of Object.entries(input)) {
      if (key === "$comment") continue;
      if (typeof value === "object" && !Array.isArray(value)) flatten(value, prefix + key + ".");
      else flat[prefix + key] = value;
    }
  }
  flatten(catalog);
  expect(en).toEqual(flat);
  expect(JSON.stringify(en)).not.toMatch(/[가-힣]/);
  expect(Object.keys(ko).sort()).toEqual([
    ...Object.keys(en), "gear.syncBar.extraFlasks", "gear.syncBar.extraCharms",
    "gear.settings.combinedAtLevel", "gear.settings.combinedEvery5",
  ].sort());
  expect(catalog).toMatchObject({ app: characters.app, chat: characters.chat, characters: characters.characters });
});

it("switches the selected header flag, tab labels and overlay text", () => {
  const korean = renderToStaticMarkup(<App />);
  expect(korean).toContain("한국어");
  expect(korean).toContain("빌드 가이드");
  applyLanguage("en");
  const english = renderToStaticMarkup(<App />);
  const header = english.slice(0, english.indexOf("</header>"));
  const group = header.slice(header.indexOf('role="group"'));
  expect(group).toContain('aria-label="Language"');
  expect(group.match(/<svg /g)).toHaveLength(2);
  expect(group).toMatch(/aria-pressed="false"[^>]+title="Switch to Korean/);
  expect(group).toContain('aria-pressed="true" title="Switch to English"');
  expect(english).toContain("Build Guide");
  expect(english).toContain("Passive Roadmap");
  expect(english).not.toMatch(/[가-힣]/);
  expect(renderToStaticMarkup(<Card card={{ kind: "noItem" }} />)).toContain("Hover over an item");
});

it("translates cached usage windows and fallback notices after a language switch", () => {
  const limit = { label: "7일 Opus", usedPercent: 25, resetsAt: null };
  expect(windowText(limit)).toContain("7일 Opus");
  applyLanguage("en");
  expect(windowText(limit)).toBe("7d Opus 25% used");
  expect(reasonText({ kind: "usedUp", window: "주간", resetsAt: null })).toBe("Weekly limit reached");
  expect(skipNote([{ provider: "claude", reason: { kind: "usedUp", window: "5시간", resetsAt: null } }], "codex"))
    .toContain("Claude 5h limit reached");
  expect(limit.label).toBe("7일 Opus");
  applyLanguage("ko");
  expect(windowText({ ...limit, label: "7d Opus" })).toBe("7일 Opus 25% 사용");
});

it("interpolates each English cardinal separately and does not re-interpret player text", () => {
  applyLanguage("en");
  expect(tx("build.badgeErrors", { count: 0 })).toBe("0 errors");
  expect(tx("build.badgeErrors", { count: 1 })).toBe("1 error");
  expect(tx("gemSyncStatus.synced", { skills: 1, links: 2 })).toBe("Equipped Gems Synced · 1 skill · 2 support links");
  expect(tx("affix.unknownMod", { text: "{text}" })).toContain("{text}");
});

it("uses locale-specific dates and prefers official English names over Korean overrides", () => {
  const name = { nameKo: "화염구", nameEn: "Fireball" };
  expect(nameOf(name)).toBe("화염구");
  expect(dateLocale()).toBe("ko-KR");
  applyLanguage("en");
  expect(nameOf(name)).toBe("Fireball");
  expect(nameOf({ ...name, nameKo: "Main spell" })).toBe("Main spell");
  expect(dateLocale()).toBe("en-US");
  const date = new Date(2026, 1, 8, 15, 7);
  expect(timeText(date.toISOString())).toBe(date.toLocaleTimeString("en-US", { hour: "2-digit", minute: "2-digit" }));
  expect(resetText(date.getTime() / 1000, date).replace(/\s/g, " ")).toBe("3:07 PM");
});

it.each(["없음", "None"])("recognizes %s in saved verdicts in both languages", (orb) => {
  const verdict = { orb, summary: "Keep it." } as ItemVerdict;
  expect(aiWhy(verdict)).toBe("Keep it.");
  applyLanguage("en");
  expect(verdictOrbText(verdict)).toBe("No useful orb to apply.");
  expect(aiWhy(verdict)).toBe("Keep it.");
});

it.each(["companion", "overlay"] as const)("loads and follows the saved language in the %s WebView", async (window) => {
  const page = { title: "", documentElement: { lang: "" } };
  vi.stubGlobal("document", page);
  const off = vi.fn();
  let change!: (lang: string) => void;
  vi.spyOn(bridge, "onEvent").mockImplementation(async (name, handler) => {
    expect(name).toBe("language-changed");
    change = handler as (lang: string) => void;
    return off;
  });
  vi.spyOn(bridge.api, "getSettings").mockResolvedValue({ language: "en" } as Settings);
  const stop = bindWindowLanguage(window);
  try {
    await vi.waitFor(() => expect(language()).toBe("en"));
    expect(page.documentElement.lang).toBe("en");
    expect(page.title).toBe("POE2 AI Coach");
    change("ko");
    expect(page.documentElement.lang).toBe("ko");
    expect(page.title).toBe(window === "companion" ? ko["meta.companionTitle"] : ko["meta.overlayTitle"]);
  } finally {
    stop();
  }
  await Promise.resolve();
  expect(off).toHaveBeenCalledOnce();
});

it("renders the character selector and its accessible labels in English", () => {
  applyLanguage("en");
  const roster = {
    current: null, autoSwitch: true, toastOnSwitch: true, characters: [], hiddenCount: 0,
    seen: [{ name: "Ash", class: "Monk", level: 4, at: Date.now() / 1000 }],
  };
  const html = renderToStaticMarkup(<CharacterSelect roster={roster} onClose={vi.fn()} onOpenSettings={vi.fn()} />);
  expect(html).toContain('aria-label="Select Character"');
  expect(html).toContain("Compare Table");
  expect(html).toContain("Manage Characters");
  expect(html).toContain("Monk · Lv. 4");
  expect(html).not.toMatch(/[가-힣]/);
});

it("uses English cardinal forms for character, name, death and file counts", () => {
  applyLanguage("en");
  expect(tx("characters.select.archivedCount", { count: 1 })).toBe("1 archived character");
  expect(tx("characters.select.archivedHiddenNote", { count: 2 })).toBe("2 archived characters are hidden from this table.");
  expect(tx("characters.select.deathsThisStage", { count: 0 })).toBe("0 deaths this stage");
  expect(tx("characters.select.deathsThisStage", { count: 1 })).toBe("1 death this stage");
  expect(tx("characters.settings.hiddenCount", { count: 1 })).toBe("1 hidden name");
  expect(tx("characters.pob.similarFiles", { count: 3 })).toBe("3 similar files");
});
