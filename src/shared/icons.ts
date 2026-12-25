// The app keeps image addresses only. The main table points to GGG’s image server
// (public/icons/icons.json, made by tools/gen-icons.mjs); the screen loads a picture from there when it shows it.
// A gem's picture is the one the game shows when it is chosen to be cut, which PoE2DB's image server has.
// No character or account data goes with it. Without the network, or for names without a picture, screens keep
// their own drawn shape.
import { useEffect, useState } from "react";
import type { Rarity } from "./types";

export const ICON_HOST = "https://web.poecdn.com/gen/image/";
export const CUT_HOST = "https://cdn.poe2db.tw/image/";

/** Each name, English or Korean, points into `urls`, which holds the part after ICON_HOST. */
export interface IconTable {
  urls: string[];
  base: Record<string, number>;
  unique: Record<string, number>;
  /** The gem as an item: a stone. Lineage supports, which are never cut, have only this one. */
  gem: Record<string, number>;
  /** The gem in the cutting window; its `urls` hold the part after CUT_HOST. */
  cut: { urls: string[]; gem: Record<string, number> };
}

const at = (table: IconTable, index: number | undefined) =>
  index !== undefined && Number.isInteger(index) && table.urls[index] ? ICON_HOST + table.urls[index] : null;

/** A unique's own picture, else its base's. */
export function itemIcon(table: IconTable | null, item: { rarity: Rarity; name: string | null; base: string }): string | null {
  if (!table) return null;
  const own = item.rarity === "unique" && item.name ? at(table, table.unique[item.name]) : null;
  return own ?? at(table, table.base[item.base]);
}

/** The picture in the cutting window; null for a gem that is not cut (or not known). */
export function cutIcon(table: IconTable | null, name: string): string | null {
  const index = table?.cut.gem[name];
  const url = Number.isInteger(index) && table?.cut.urls[index!];
  return url ? CUT_HOST + url : null;
}

export function gemIcon(table: IconTable | null, name: string): string | null {
  return cutIcon(table, name) ?? (table && at(table, table.gem[name]));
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
