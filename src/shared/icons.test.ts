import { describe, expect, it } from "vitest";
import { gemIcon, ICON_HOST, itemIcon, type IconTable } from "./icons";

const table: IconTable = {
  urls: ["a/Ring.png", "b/AbAeterno.png", "c/Boots.png", "d/Fireball.png"],
  base: { "Sapphire Ring": 0, "사파이어 반지": 0, "Leather Shoes": 2, "가죽 신발": 2 },
  unique: { "Ab Aeterno": 1, "아브 아이테르노": 1 },
  gem: { Fireball: 3, 화염구: 3 },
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
  it("are found by English or Korean name", () => {
    expect(gemIcon(table, "Fireball")).toBe(`${ICON_HOST}d/Fireball.png`);
    expect(gemIcon(table, "화염구")).toBe(`${ICON_HOST}d/Fireball.png`);
    expect(gemIcon(table, "Nothing")).toBeNull();
    expect(gemIcon(null, "Fireball")).toBeNull();
  });
});

it("uses only verified fallback addresses for gems missing from the primary index", () => {
  expect(gemIcon(table, "Shroud")).toBe("https://cdn.poe2db.tw/image/Art/2DItems/Gems/New/ShadowSmokeBombSkillGem.webp");
  expect(gemIcon({ ...table, gem: { Shroud: 3 } }, "Shroud")).toBe(ICON_HOST + "d/Fireball.png");
  expect(gemIcon(table, "https://invalid.example/skill")).toBeNull();
  expect(gemIcon(table, "constructor")).toBeNull();
});
