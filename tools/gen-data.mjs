// Regenerates crates/coach-core/data/{passives,gems,ascendancies}.json and SOURCES.md.
// Sources: GGG's official passive tree export and PoB2's gem table (gameId = id used in .build files).
// Run: node tools/gen-data.mjs
import fs from "node:fs";
import path from "node:path";

const OUT = path.join(import.meta.dirname, "..", "crates", "coach-core", "data");
const UA = { "User-Agent": "poe2-coach-gen-data" };
const SOURCES = [
  { repo: "grindinggear/poe2-skilltree-export", file: "data.json" },
  { repo: "PathOfBuildingCommunity/PathOfBuilding-PoE2", file: "src/Data/Gems.lua" },
];

async function text(url) {
  const r = await fetch(url, { headers: UA });
  if (!r.ok) throw new Error(`${r.status} ${url}`);
  return r.text();
}
async function commitOf({ repo, file }) {
  const j = JSON.parse(await text(`https://api.github.com/repos/${repo}/commits?path=${encodeURIComponent(file)}&per_page=1`));
  return { sha: j[0].sha, date: j[0].commit.committer.date };
}
// Fetch the exact commit SOURCES.md names, not whatever HEAD is by then.
const raw = (s, sha) => `https://raw.githubusercontent.com/${s.repo}/${sha}/${s.file}`;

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
  // Unreleased ascendancies have no name in the export; skip them.
  return tree.classes.flatMap((c) =>
    (c.ascendancies || []).filter((a) => a.id && a.name).map((a) => ({ id: a.id, name: a.name, class: c.name })),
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
    out.push({ game_id: gameId, pob_key: m[1], name, support: /\n\t\t\tsupport = true,/.test(body) });
  }
  return out;
}

function assertUnique(list, key, what) {
  const seen = new Set();
  for (const x of list) {
    if (seen.has(x[key])) throw new Error(`duplicate ${what} ${key}: ${x[key]}`);
    seen.add(x[key]);
  }
}

const [treeSrc, gemSrc] = SOURCES;
const [treeCommit, gemCommit] = [await commitOf(treeSrc), await commitOf(gemSrc)];
const tree = JSON.parse(await text(raw(treeSrc, treeCommit.sha)));
const lua = await text(raw(gemSrc, gemCommit.sha));
const p = passives(tree), a = ascendancies(tree), g = gems(lua);
if (p.length < 1000 || g.length < 300 || a.length < 10) throw new Error(`suspicious counts: ${p.length} ${g.length} ${a.length}`);
assertUnique(p, "id", "passive");
assertUnique(p, "hash", "passive");
assertUnique(g, "game_id", "gem");
fs.mkdirSync(OUT, { recursive: true });
fs.writeFileSync(path.join(OUT, "passives.json"), JSON.stringify(p));
fs.writeFileSync(path.join(OUT, "gems.json"), JSON.stringify(g));
fs.writeFileSync(path.join(OUT, "ascendancies.json"), JSON.stringify(a, null, 1));
const lines = ["# 게임 데이터 출처", "", "`node tools/gen-data.mjs`로 만든다. 직접 고치지 않는다.", ""];
for (const [s, c] of [[treeSrc, treeCommit], [gemSrc, gemCommit]]) {
  lines.push(`- ${raw(s, c.sha)}`, `  - 커밋 날짜 ${c.date}`);
}
lines.push("", `생성: ${new Date().toISOString()} · 패시브 ${p.length}개, 젬 ${g.length}개, 전직 ${a.length}개`, "");
fs.writeFileSync(path.join(OUT, "SOURCES.md"), lines.join("\n"));
console.log(`passives ${p.length}, gems ${g.length}, ascendancies ${a.length}`);
