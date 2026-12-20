// Regenerates crates/coach-core/data/{mods,items}.json and the item-modifier part of SOURCES.md.
// Three sources, joined (design 2026-12-19-item-eval-tiers, section 4):
//   Exiled Exchange 2 (MIT): Korean stat text -> trade stat number, Korean item names.
//   Path of Building PoE2 (MIT): modifiers (group, prefix/suffix, level, spawn tags, trade numbers) and bases.
//   poe2db.tw (CC BY-NC-SA 3.0, Krakenbul's community estimates): spawn weights per item type.
// Run: node tools/gen-mods.mjs
import fs from "node:fs";
import path from "node:path";
import { commitOf, mapLimit, raw, text, writeSourcesSection } from "./lib.mjs";

const OUT = path.join(import.meta.dirname, "..", "crates", "coach-core", "data");
const EE2 = { repo: "Kvan7/Exiled-Exchange-2", dir: "renderer/public/data/ko" };
const POB = { repo: "PathOfBuildingCommunity/PathOfBuilding-PoE2", dir: "src/Data" };
const BASE_FILES = [
  "amulet", "axe", "belt", "body", "boots", "bow", "claw", "crossbow", "dagger", "flail", "focus", "gloves",
  "helmet", "mace", "quiver", "ring", "sceptre", "shield", "spear", "staff", "sword", "talisman", "traptool", "wand",
];
/** poe2db page per PoB base type. Armour pages also name the attribute (`Gloves_str_dex`). */
const PAGES = {
  Amulet: "Amulets", Belt: "Belts", Ring: "Rings", Quiver: "Quivers", Focus: "Foci", Bow: "Bows", Crossbow: "Crossbows",
  Wand: "Wands", Sceptre: "Sceptres", Spear: "Spears", Flail: "Flails", Claw: "Claws", Dagger: "Daggers",
  Talisman: "Talismans", Trap: "Traps", "One Hand Axe": "One_Hand_Axes", "Two Hand Axe": "Two_Hand_Axes",
  "One Hand Mace": "One_Hand_Maces", "Two Hand Mace": "Two_Hand_Maces", "One Hand Sword": "One_Hand_Swords",
  "Two Hand Sword": "Two_Hand_Swords", Staff: "Staves", Warstaff: "Quarterstaves",
};
const ARMOUR_PAGES = { "Body Armour": "Body_Armours", Boots: "Boots", Gloves: "Gloves", Helmet: "Helmets" };
/** Base kinds poe2db has no weight page for: the app counts options for them instead (design 5.6). */
const NO_PAGE = new Set(["Shields_str", "Shields_str_dex", "Shields_str_int", "Boots_str_dex_int", "Gloves_str_dex_int", "Helmets_str_dex_int"]);

const fileAt = (src, commit, file) => raw(src.repo, commit.sha, `${src.dir}/${file}`);
const ndjson = (text) => text.split("\n").filter((l) => l.trim()).map((l) => JSON.parse(l));

/** Like `stat_key` in coach-core/src/mods.rs (which keys these texts again): every number or `#` becomes `#`, a sign before it goes. */
const normalize = (s) => s.replace(/[+-]?(\d+(\.\d+)?|#)/g, "#").replace(/\s+/g, " ").trim();

function parseMods(lua) {
  const mods = [];
  const line = /^\t\["([^"]+)"\] = \{ type = "(Prefix|Suffix)", affix = "((?:[^"\\]|\\.)*)", (.*)$/gm;
  for (const m of lua.matchAll(line)) {
    const body = m[4];
    const level = Number(body.match(/\blevel = (\d+)/)?.[1]);
    const group = body.match(/\bgroup = "([^"]*)"/)?.[1];
    const keys = [...(body.match(/\bweightKey = \{([^}]*)\}/)?.[1] ?? "").matchAll(/"([^"]+)"/g)].map((x) => x[1]);
    const vals = (body.match(/\bweightVal = \{([^}]*)\}/)?.[1] ?? "").split(",").map((x) => x.trim()).filter(Boolean).map(Number);
    const stats = [...(body.match(/\btradeHashes = \{(.*)$/)?.[1] ?? "").matchAll(/\[(\d+)\] =/g)].map((x) => Number(x[1]));
    if (!group || !Number.isFinite(level) || keys.length !== vals.length) throw new Error(`cannot read modifier ${m[1]}`);
    mods.push({ id: m[1], name: m[3], group, affix: m[2].toLowerCase(), level, stats, spawn: keys.map((k, i) => [k, vals[i]]) });
  }
  return mods;
}

function parseBases(lua) {
  const out = [];
  for (const m of lua.matchAll(/itemBases\["[^"]+"\] = \{\n([\s\S]*?)\n\}/g)) {
    const b = m[1];
    const name = b.match(/\tname = "((?:[^"\\]|\\.)*)"/)?.[1];
    const type = b.match(/\ttype = "([^"]+)"/)?.[1];
    const subType = b.match(/\tsubType = "([^"]+)"/)?.[1];
    // genesis_tree_* tags belong to a league passive tree, not to what normally rolls on the base.
    const tags = [...(b.match(/\ttags = \{([^}]*)\}/)?.[1] ?? "").matchAll(/(\w+) = true/g)]
      .map((x) => x[1])
      .filter((t) => !t.startsWith("genesis_tree"));
    if (name && type) out.push({ name, type, subType, tags });
  }
  return out;
}

/** PoB files quarterstaves as staves of subtype Warstaff; the game and poe2db keep them apart. */
const kindOf = (base) => (base.subType === "Warstaff" ? "Warstaff" : base.type);

/** Whether a modifier rolls on a base: the first of its spawn tags the base has decides (as in mods.rs). */
const rollsOn = (m, base) => (m.spawn.find(([tag]) => base.tags.includes(tag))?.[1] ?? 0) > 0;

/** The poe2db page whose weights apply to a base, or null for a base no page covers. */
function pageOf(base) {
  if (base.type === "Shield") {
    if (base.tags.includes("dex_shield")) return "Bucklers";
    const attr = base.tags.find((t) => t.endsWith("_shield"))?.replace(/_shield$/, "");
    return attr ? `Shields_${attr}` : null;
  }
  if (ARMOUR_PAGES[base.type]) {
    const attr = base.tags.find((t) => /^(str|dex|int)(_(str|dex|int))*_armour$/.test(t))?.replace(/_armour$/, "");
    return attr ? `${ARMOUR_PAGES[base.type]}_${attr}` : null;
  }
  return PAGES[kindOf(base)] ?? null;
}

/** `new ModsView({...})` on a poe2db page: the JSON object, read by matching braces outside strings. */
function modsView(html, page) {
  const at = html.indexOf("new ModsView(");
  if (at < 0) throw new Error(`poe2db ${page}: no ModsView (the page layout changed?)`);
  const start = at + "new ModsView(".length;
  let depth = 0;
  for (let i = start; i < html.length; i++) {
    const c = html[i];
    if (c === '"') {
      for (i++; html[i] !== '"'; i++) if (html[i] === "\\") i++;
    } else if (c === "{") depth++;
    else if (c === "}" && --depth === 0) return JSON.parse(html.slice(start, i + 1));
  }
  throw new Error(`poe2db ${page}: ModsView does not end`);
}

const [eeCommit, pobCommit] = await Promise.all([commitOf(EE2.repo, EE2.dir), commitOf(POB.repo, POB.dir)]);
const [statsText, namesText, modText, ...baseTexts] = await Promise.all([
  text(fileAt(EE2, eeCommit, "stats.ndjson")),
  text(fileAt(EE2, eeCommit, "items.ndjson")),
  text(fileAt(POB, pobCommit, "ModItem.lua")),
  ...BASE_FILES.map((f) => text(fileAt(POB, pobCommit, `Bases/${f}.lua`))),
]);
const stats = ndjson(statsText);
const names = ndjson(namesText);
const allMods = parseMods(modText);
const pobBases = baseTexts.flatMap(parseBases);

const koByEn = new Map(names.filter((n) => n.namespace === "ITEM").map((n) => [n.refName, n.name]));
const bases = [];
let noKorean = 0, noPage = 0;
for (const b of pobBases) {
  const ko = koByEn.get(b.name);
  const page = pageOf(b);
  if (!ko) { noKorean++; continue; }
  if (!page) { noPage++; continue; }
  bases.push({ ko, en: b.name, class: kindOf(b), tags: b.tags, page });
}
const baseTags = new Set(bases.flatMap((b) => b.tags));
const mods = allMods.filter((m) => m.spawn.some(([tag, w]) => w > 0 && baseTags.has(tag)));
const hashes = new Set(mods.flatMap((m) => m.stats));

// Korean text per trade number. One text can name several numbers (a local and a global stat).
const koByHash = new Map();
const enByHash = new Map();
// Most lines hold one stat; a few hold a "stats" list of related ones.
for (const s of stats.flatMap((x) => x.stats ?? [x])) {
  for (const id of s.trade?.ids?.explicit ?? []) {
    const hash = Number(id.replace("explicit.stat_", ""));
    if (!hashes.has(hash)) continue;
    if (!enByHash.has(hash)) enByHash.set(hash, s.ref);
    const list = koByHash.get(hash) ?? [];
    for (const m of s.matchers) {
      const key = normalize(m.string);
      if (!m.string.includes("\n") && !list.includes(key)) list.push(key);
    }
    koByHash.set(hash, list);
  }
}
const statOut = [...koByHash].map(([hash, ko]) => ({ hash, en: enByHash.get(hash), ko })).sort((a, b) => a.hash - b.hash);
const noText = [...hashes].filter((h) => !koByHash.has(h)).length;

// Weights: a poe2db row and a PoB modifier are the same when the affix name ("Glinting"), level and
// prefix/suffix agree. Group names differ between the two (poe2db "PhysicalDamage", PoB "LocalPhysicalDamage").
const modKey = (name, level, affix) => `${name}|${level}|${affix}`;
const byKey = new Map();
for (const m of mods) {
  const k = modKey(m.name, m.level, m.affix);
  byKey.set(k, [...(byKey.get(k) ?? []), m.id]);
}
const weights = {};
let unjoined = 0;
const pages = [...new Set(bases.map((b) => b.page))].filter((p) => !NO_PAGE.has(p)).sort();
const views = await mapLimit(pages, 4, async (page) => modsView(await text(`https://poe2db.tw/us/${page}`), page));
for (const [i, page] of pages.entries()) {
  const view = views[i];
  const w = {};
  for (const row of view.normal) {
    const affix = row.ModGenerationTypeID === "1" ? "prefix" : row.ModGenerationTypeID === "2" ? "suffix" : null;
    const ids = affix && byKey.get(modKey(row.Name, Number(row.Level), affix));
    if (!ids) { unjoined++; continue; }
    for (const id of ids) w[id] = Number(row.DropChance);
  }
  if (Object.keys(w).length < 20) throw new Error(`poe2db ${page}: only ${Object.keys(w).length} weights joined`);
  weights[page] = w;
}
// The other way round: modifiers that roll on a weighted page's bases but have no poe2db row there get
// the pool's median weight. A few special bases do this (in 2026-12: Grasping Mail's all-attribute pool,
// Trarthan Cannon's grenade modifiers, 134 of 7404); many more would mean the base tags changed, as when
// a league tag leaks modifiers in.
let unweighted = 0, weighted = 0;
for (const page of pages) {
  const pageBases = bases.filter((b) => b.page === page);
  const pool = mods.filter((m) => pageBases.some((b) => rollsOn(m, b)));
  weighted += pool.length;
  unweighted += pool.filter((m) => !(m.id in weights[page])).length;
}
if (unweighted > 0.05 * weighted) throw new Error(`${unweighted} of ${weighted} pool modifiers have no poe2db weight: did the base tags change?`);

// One unique can be listed once per base it drops on; keep one entry per name.
const uniques = [...new Map(names.filter((n) => n.namespace === "UNIQUE" && n.refName).map((n) => [n.refName, n.name]))]
  .map(([en, ko]) => ({ ko, en }))
  .sort((x, y) => x.en.localeCompare(y.en));
const bothSides = [...hashes].filter((h) => new Set(mods.filter((m) => m.stats.includes(h)).map((m) => m.affix)).size > 1).length;

console.error(`trade numbers on the kept modifiers ${hashes.size}, with Korean text ${statOut.length}`);
if (mods.length < 800 || bases.length < 300 || statOut.length < 0.8 * hashes.size || uniques.length < 100) {
  throw new Error(`suspicious counts: mods ${mods.length}, bases ${bases.length}, stats ${statOut.length}, uniques ${uniques.length}`);
}
const modsJson = JSON.stringify({ mods: mods.map(({ name, ...m }) => m), stats: statOut, weights });
const itemsJson = JSON.stringify({ bases, uniques });
fs.writeFileSync(path.join(OUT, "mods.json"), modsJson);
fs.writeFileSync(path.join(OUT, "items.json"), itemsJson);

// SOURCES.md: replace only this script's section, so gen-data.mjs's part stays.
const HEAD = "## 아이템 옵션 데이터 `mods.json`, `items.json`";
const section = [
  HEAD, "",
  "`node tools/gen-mods.mjs`로 만든다. 직접 고치지 않는다.", "",
  `- Exiled Exchange 2 (MIT): ${fileAt(EE2, eeCommit, "stats.ndjson")}, items.ndjson`, `  - 커밋 날짜 ${eeCommit.date}`,
  `- Path of Building PoE2 (MIT): ${fileAt(POB, pobCommit, "ModItem.lua")}, Bases/*.lua`, `  - 커밋 날짜 ${pobCommit.date}`,
  `- poe2db.tw 아이템 종류별 옵션 가중치(DropChance), ${new Date().toISOString().slice(0, 10)}에 받음.`,
  "  - CC BY-NC-SA 3.0. Krakenbul의 커뮤니티 추정치다(https://poe2db.tw/us/weightings). 개인용이고 상업적으로 쓰지 않는다.",
  `  - 페이지 ${Object.keys(weights).length}개. 가중치 페이지가 없는 종류(옵션 수로 셈): ${[...NO_PAGE].join(", ")}`, "",
  `옵션 ${mods.length}개, 베이스 ${bases.length}개, 고유 ${uniques.length}개, 한국어 문장 ${statOut.length}개.`,
  `한국어 문장이 없는 거래 번호 ${noText}개, 가중치와 잇지 못한 poe2db 줄 ${unjoined}개, poe2db 줄이 없어 중앙값을 쓴 옵션 ${unweighted}/${weighted}개, 접두·접미 양쪽에 있는 번호 ${bothSides}개,`,
  `한국어 이름이 없어 뺀 베이스 ${noKorean}개, 가중치 페이지를 정할 수 없어 뺀 베이스 ${noPage}개.`, "",
].join("\n");
writeSourcesSection(path.join(OUT, "SOURCES.md"), HEAD, section);

console.log(`mods ${mods.length}, bases ${bases.length}, uniques ${uniques.length}, stats ${statOut.length}, weight pages ${Object.keys(weights).length}`);
console.log(`no Korean text ${noText}, unjoined poe2db rows ${unjoined}, median-weighted ${unweighted}/${weighted}, both-side numbers ${bothSides}, bases without Korean ${noKorean}, without page ${noPage}`);
console.log(`mods.json ${(modsJson.length / 1024).toFixed(0)} KB, items.json ${(itemsJson.length / 1024).toFixed(0)} KB`);
