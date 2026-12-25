import { describe, expect, it } from "vitest";
import icons from "../../public/icons/icons.json";
import tauri from "../../src-tauri/tauri.conf.json";
import { CUT_HOST, cutIcon, gemIcon, ICON_HOST, itemIcon, type IconTable } from "./icons";

const table: IconTable = {
  urls: ["a/Ring.png", "b/AbAeterno.png", "c/Boots.png", "d/Fireball.png"],
  base: { "Sapphire Ring": 0, "사파이어 반지": 0, "Leather Shoes": 2, "가죽 신발": 2 },
  unique: { "Ab Aeterno": 1, "아브 아이테르노": 1 },
  gem: { Fireball: 3, 화염구: 3, "Uhtred's Omen": 0 },
  cut: { urls: ["art/fireball.webp"], gem: { Fireball: 0, 화염구: 0 } },
};

describe("item pictures", () => {
  it("a unique shows its own picture, by its English or Korean name", () => {
    expect(itemIcon(table, { rarity: "unique", name: "Ab Aeterno", base: "Leather Shoes" })).toBe(`${ICON_HOST}b/AbAeterno.png`);
    expect(itemIcon(table, { rarity: "unique", name: "아브 아이테르노", base: "가죽 신발" })).toBe(`${ICON_HOST}b/AbAeterno.png`);
  });

  it("other items show their base, and a unique without a picture falls back to its base", () => {
    expect(itemIcon(table, { rarity: "rare", name: "Doom Loop", base: "Sapphire Ring" })).toBe(`${ICON_HOST}a/Ring.png`);
    expect(itemIcon(table, { rarity: "magic", name: null, base: "사파이어 반지" })).toBe(`${ICON_HOST}a/Ring.png`);
    expect(itemIcon(table, { rarity: "unique", name: "Unknown Thing", base: "Leather Shoes" })).toBe(`${ICON_HOST}c/Boots.png`);
  });

  it("nothing known, or no table yet, gives no picture", () => {
    expect(itemIcon(table, { rarity: "rare", name: null, base: "Mystery Base" })).toBeNull();
    expect(itemIcon(null, { rarity: "rare", name: null, base: "Sapphire Ring" })).toBeNull();
  });
});

describe("gem pictures", () => {
  it("are the cutting window's, by English or Korean name", () => {
    expect(gemIcon(table, "Fireball")).toBe(`${CUT_HOST}art/fireball.webp`);
    expect(gemIcon(table, "화염구")).toBe(`${CUT_HOST}art/fireball.webp`);
    expect(gemIcon(table, "Nothing")).toBeNull();
    expect(gemIcon(null, "Fireball")).toBeNull();
  });
});

it("a gem that is never cut keeps its item picture, and names never become addresses", () => {
  expect(cutIcon(table, "Uhtred's Omen")).toBeNull();
  expect(gemIcon(table, "Uhtred's Omen")).toBe(ICON_HOST + "a/Ring.png");
  expect(gemIcon(table, "https://invalid.example/skill")).toBeNull();
  expect(gemIcon(table, "constructor")).toBeNull();
});

it("every address of the shipped table may load under the app's content security policy", () => {
  const shipped = icons as unknown as IconTable;
  const allowed = tauri.app.security.csp.split(";").find((part) => part.trim().startsWith("img-src"))!.trim().split(/\s+/).slice(1);
  expect(shipped.cut.urls.filter((url) => !allowed.some((a) => (CUT_HOST + url).startsWith(a)))).toEqual([]);
  // Tiers of one support share a picture, so screens show the numeral beside it.
  expect(cutIcon(shipped, "Rapid Attacks I")).toBe(cutIcon(shipped, "Rapid Attacks II"));
  expect(cutIcon(shipped, "빠른 공격 II")).toBe(cutIcon(shipped, "Rapid Attacks II"));
});
