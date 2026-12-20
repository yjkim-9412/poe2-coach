// Item and gem pictures. The app keeps only where each picture lives on GGG's own image server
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

const at = (table: IconTable, index: number | undefined) => (index === undefined ? null : ICON_HOST + table.urls[index]);

/** A unique's own picture, else its base's. */
export function itemIcon(table: IconTable | null, item: { rarity: Rarity; name: string | null; base: string }): string | null {
  if (!table) return null;
  const own = item.rarity === "unique" && item.name ? at(table, table.unique[item.name]) : null;
  return own ?? at(table, table.base[item.base]);
}

export function gemIcon(table: IconTable | null, name: string): string | null {
  return table ? at(table, table.gem[name]) : null;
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
