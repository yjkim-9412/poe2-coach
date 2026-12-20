// The app keeps image addresses only. The main table points to GGG’s image server
// (public/icons/icons.json, made by tools/gen-icons.mjs); the screen loads a picture from there when it shows it.
// No character or account data goes with it. Without the network, or for names without a picture, screens keep
// their own drawn shape.
import { useEffect, useState } from "react";
import type { Rarity } from "./types";

export const ICON_HOST = "https://web.poecdn.com/gen/image/";

/** Each name, English or Korean, points into `urls`, which holds the part after ICON_HOST. */
export interface IconTable {
  urls: string[];
  base: Record<string, number>;
  unique: Record<string, number>;
  gem: Record<string, number>;
}

const at = (table: IconTable, index: number | undefined) =>
  index !== undefined && Number.isInteger(index) && table.urls[index] ? ICON_HOST + table.urls[index] : null;

/** A unique's own picture, else its base's. */
export function itemIcon(table: IconTable | null, item: { rarity: Rarity; name: string | null; base: string }): string | null {
  if (!table) return null;
  const own = item.rarity === "unique" && item.name ? at(table, table.unique[item.name]) : null;
  return own ?? at(table, table.base[item.base]);
}

// Gaps in the pinned EE2 table. Confirmed on the corresponding PoE2DB /us/<name>
// pages. Skills granted without a socketable gem use the skill icon. No URL is
// constructed from plan text, a character name, or a locally configured path.
const extraGemArt = new Map<string, string>([
  ["Shroud", "Art/2DItems/Gems/New/ShadowSmokeBombSkillGem.webp"],
  ["Durability I", "Art/2DItems/Gems/New/NewSupport/DurabilitySupportGem.webp"],
  ["Blinding Potency", "Art/2DItems/Gems/New/NewSupport/BlindSupportGem.webp"],
  ["Into the Breach", "art/2dart/skillicons/4k/monkbreachwalk.webp"],
  ["Remnant Potency", "Art/2DItems/Gems/New/NewSupport/InterludeSupportGem.webp"],
  ["Abundant Remnants II", "Art/2DItems/Gems/New/NewSupport/AdditionalRemnantSupportGem.webp"],
  ["Durability II", "Art/2DItems/Gems/New/NewSupport/DurabilitySupportGem.webp"],
  ["Blazing Vortex", "art/2dart/skillicons/4k/theflameofhope.webp"],
  ["Heavy Projectiles II", "Art/2DItems/Gems/New/NewSupport/SlowerProjectilesSupportGem.webp"],
  ["Surprise Attack", "Art/2DItems/Gems/New/NewSupport/BlindSupportGem.webp"],
  ["Keeper of the Flame", "art/2dart/skillicons/4k/summonkeeperoftheflamemonk.webp"],
]);

export function gemIcon(table: IconTable | null, name: string): string | null {
  const primary = table && at(table, table.gem[name]);
  if (primary) return primary;
  const extra = extraGemArt.get(name);
  return extra ? "https://cdn.poe2db.tw/image/" + extra : null;
}

let loading: Promise<IconTable | null> | null = null;

/** The table, read once per window; null when it cannot be read. */
export function loadIcons(): Promise<IconTable | null> {
  loading ??= fetch("/icons/icons.json")
    .then((r) => (r.ok ? (r.json() as Promise<IconTable>) : null))
    .catch(() => null);
  return loading;
}

export function useIcons(): IconTable | null {
  const [table, setTable] = useState<IconTable | null>(null);
  useEffect(() => {
    let live = true;
    loadIcons().then((t) => live && setTable(t));
    return () => {
      live = false;
    };
  }, []);
  return table;
}
