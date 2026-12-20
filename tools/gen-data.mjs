// Regenerates crates/coach-core/data/{passives,gems,ascendancies}.json and its part of SOURCES.md.
// Sources: GGG's official passive tree export and PoB2's gem table (gameId = id used in .build files).
// Run: node tools/gen-data.mjs — or with --pinned, again at the commits SOURCES.md already names (to add a field
// without moving to newer game data).
import fs from "node:fs";
import path from "node:path";
import { commitOf, raw, text, writeSourcesSection } from "./lib.mjs";

const OUT = path.join(import.meta.dirname, "..", "crates", "coach-core", "data");
const SOURCES = [
  { repo: "grindinggear/poe2-skilltree-export", file: "data.json" },
  { repo: "PathOfBuildingCommunity/PathOfBuilding-PoE2", file: "src/Data/Gems.lua" },
];

const fileAt = (s, sha) => raw(s.repo, sha, s.file);

function nodeKind(n) {
  if (n.isKeystone) return "keystone";
  if (n.isNotable) return "notable";
  if (n.isMastery || n.isJewelSocket || n.isAscendancyStart || n.classStartIndex) return "other";
  return "small";
}

function passives(tree) {
  const out = [];
  for (const [hash, n] of Object.entries(tree.nodes)) {
    if (!n.id || !n.name) continue;
    const o = { id: n.id, hash: Number(hash), name: n.name, kind: nodeKind(n) };
    if (n.ascendancyId) o.ascendancy = n.ascendancyId;
    out.push(o);
  }
  out.sort((a, b) => a.hash - b.hash);
  return out;
}

function ascendancies(tree) {
  // Unreleased ascendancies have no name in the export; skip them. `picture` is the place in the export's list,
  // unreleased ones counted: the class picture sheets (public/tree/background-*.webp) hold the base class, then
  // one picture for each entry in this order.
  return tree.classes.flatMap((c) =>
    (c.ascendancies || [])
      .map((a, i) => ({ id: a.id, name: a.name, class: c.name, picture: i + 1 }))
      .filter((a) => a.id && a.name),
  );
}

function gems(lua) {
  const out = [];
  const entry = /\n\t\["([^"]+)"\] = \{([\s\S]*?)\n\t\},/g;
  for (const m of lua.matchAll(entry)) {
    const body = m[2];
    const name = body.match(/\n\t\tname = "((?:[^"\\]|\\.)*)"/)?.[1];
    const gameId = body.match(/\n\t\tgameId = "((?:[^"\\]|\\.)*)"/)?.[1];
    const variantId = body.match(/\n\t\tvariantId = "((?:[^"\\]|\\.)*)"/)?.[1] ?? "";
    // Skills granted by unique items share names with real gems (Spark, Lightning Bolt) but cannot be socketed.
    if (!name || !gameId || variantId.startsWith("Unique")) continue;
    // Tier is the minimum uncut gem level, independent of the character's
    // build schedule, the name's Roman numeral and naturalMaxLevel.
    const tier = Number(body.match(/\n\t\tTier = (\d+),/)?.[1]);
    const gem = { game_id: gameId, pob_key: m[1], name, support: /\n\t\t\tsupport = true,/.test(body) };
    if (tier > 0) gem.uncut_level = tier;
    out.push(gem);
  }
  return out;
}

// In the pinned PoB2 table the persistent spirit gem tiers are 4, 8 and 14.
// Exclude supports, granted skills (tier 0) and persistent minion skill gems.
function spiritGemIds(lua, gems) {
  const keys = new Set(gems.filter(g => !g.support).map(g => g.game_id));
  const ids = new Set();
  for (const [, body] of lua.matchAll(/\n\t\["[^"]+"\] = \{([\s\S]*?)\n\t\},/g)) {
    const id = body.match(/\n\t\tgameId = "([^"]+)"/)?.[1];
    if (keys.has(id) && /\n\t\t\tpersistent = true,/.test(body) && /\n\t\tTier = (4|8|14),/.test(body)) {
      ids.add(id);
    }
  }
  if (!ids.size) throw new Error("Missing spirit gem metadata");
  return [...ids].sort().join("\n") + "\n";
}

function assertUnique(list, key, what) {
  const seen = new Set();
  for (const x of list) {
    if (seen.has(x[key])) throw new Error(`duplicate ${what} ${key}: ${x[key]}`);
    seen.add(x[key]);
  }
}

const [treeSrc, gemSrc] = SOURCES;
/** The commit and date SOURCES.md names for `s`. */
function pinnedCommit(s) {
  const md = fs.readFileSync(path.join(OUT, "SOURCES.md"), "utf8");
  const m = md.match(new RegExp(`${s.repo}/([0-9a-f]{40})/${s.file}\\n  - 커밋 날짜 (\\S+)`));
  if (!m) throw new Error(`SOURCES.md names no ${s.repo} commit`);
  return { sha: m[1], date: m[2] };
}
const commitFor = process.argv.includes("--pinned") ? async (s) => pinnedCommit(s) : (s) => commitOf(s.repo, s.file);
const [treeCommit, gemCommit] = await Promise.all([commitFor(treeSrc), commitFor(gemSrc)]);
const [treeText, lua] = await Promise.all([text(fileAt(treeSrc, treeCommit.sha)), text(fileAt(gemSrc, gemCommit.sha))]);
const tree = JSON.parse(treeText);
const p = passives(tree), a = ascendancies(tree), g = gems(lua);
if (p.length < 1000 || g.length < 300 || a.length < 10) throw new Error(`suspicious counts: ${p.length} ${g.length} ${a.length}`);
assertUnique(p, "id", "passive");
assertUnique(p, "hash", "passive");
assertUnique(g, "game_id", "gem");
if (!g.some(gem => gem.support && gem.uncut_level) || !g.some(gem => !gem.support && gem.uncut_level)) {
  throw new Error("Missing gem cutting tiers");
}
fs.mkdirSync(OUT, { recursive: true });
fs.writeFileSync(path.join(OUT, "passives.json"), JSON.stringify(p));
fs.writeFileSync(path.join(OUT, "gems.json"), JSON.stringify(g));
fs.writeFileSync(path.join(OUT, "spirit-gems.txt"), spiritGemIds(lua, g));
fs.writeFileSync(path.join(OUT, "ascendancies.json"), JSON.stringify(a, null, 1));
const lines = ["# 게임 데이터 출처", "", "`node tools/gen-data.mjs`로 만든다. 직접 고치지 않는다.", ""];
for (const [s, c] of [[treeSrc, treeCommit], [gemSrc, gemCommit]]) {
  lines.push(`- ${fileAt(s, c.sha)}`, `  - 커밋 날짜 ${c.date}`);
}
lines.push("", `생성: ${new Date().toISOString()} · 패시브 ${p.length}개, 젬 ${g.length}개, 전직 ${a.length}개`, "");
// Only this script's part: the other sections (gen-mods.mjs, the hand-written orb table) stay.
writeSourcesSection(path.join(OUT, "SOURCES.md"), lines[0], lines.join("\n"));
console.log(`passives ${p.length}, gems ${g.length}, ascendancies ${a.length}`);
