import { tx } from "./i18n";
import type { GemName } from "./types";
import { GameArt } from "./GameArt";
import { cutIcon, gemIcon, type IconTable } from "./icons";
import "./gem-picture.css";

const TIER = / (I{1,3}|IV|V)$/;

/** "II" of "Rapid Attacks II". Tiers of one support look alike, so the numeral tells them apart. */
export const gemTier = (gem: GemName) => TIER.exec(gem.nameEn)?.[1] ?? null;

const family = (gem: GemName) => gem.nameEn.replace(TIER, "");

/** What to check while cutting or socketing this support; null when nothing can go wrong. */
export function supportWarning(gem: GemName, hole: number | null, replaces: GemName | null): string | null {
  if (replaces) {
    const tier = gemTier(gem);
    return tier && family(gem) === family(replaces) ? tx("gems.samePicture", { old: replaces.name, tier }) : null;
  }
  if (hole !== 3 && hole !== 4 && hole !== 5) return null;
  return tx("gems.orbNeeded", { count: hole - 1, orb: tx(`gems.orb.${hole}`) });
}

/** The uncut gem to use, or why there is none to name. A missing level alone does not make a support a lineage one. */
export function uncutText(table: IconTable | null, gem: GemName & { uncutLevel: number | null }, kind: "link" | "skill" | "spirit"): string {
  if (gem.uncutLevel) return tx("gems.uncut", { type: tx(`gems.kind.${kind}`), level: gem.uncutLevel });
  if (kind !== "link") return tx("gems.granted");
  return table && !cutIcon(table, gem.nameEn) && gemIcon(table, gem.nameEn) ? tx("gems.lineage") : tx("gems.uncutUnknown");
}

function Facet() {
  return (
    <svg viewBox="0 0 16 19" fill="none" aria-hidden="true">
      <path d="M8 1 15 6 13 14 8 18 3 14 1 6Z" stroke="currentColor" fill="currentColor" fillOpacity=".16" />
      <path d="M8 1 11 7 8 15 5 7Z" fill="currentColor" fillOpacity=".75" />
      <path d="M1 6 5 7 3 14M15 6 11 7 13 14M8 15V18" stroke="currentColor" strokeWidth=".8" />
      <path d="M8 1 5 7 1 6Z" fill="white" fillOpacity=".55" />
    </svg>
  );
}

/** A gem as the cutting window shows it: supports round, skills square. `ring` marks it as the one to act on. */
export function GemPicture({ table, gem, support, size, ring = "" }: {
  table: IconTable | null;
  gem: GemName;
  support: boolean;
  size: number;
  ring?: "" | "now" | "ahead";
}) {
  const src = gemIcon(table, gem.nameEn) ?? gemIcon(table, gem.name);
  const tier = support && gemTier(gem);
  return (
    <span className={`gem-pic ${support ? "round" : "square"} ${ring}`} aria-hidden="true" style={{ width: size, height: size }}>
      <GameArt key={src} src={src} fallback={<Facet />} size={size} />
      {tier && <b>{tier}</b>}
    </span>
  );
}
