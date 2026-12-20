// Regenerates public/tree/ — the passive tree the 패시브 로드맵 screen draws, and the class pictures of the
// character screens.
// Source: GGG's official passive tree export, at the commit crates/coach-core/data/SOURCES.md names, so node ids
// match passives.json. Nothing comes from the game client or its files.
// Run: node tools/gen-tree.mjs
import fs from "node:fs";
import path from "node:path";

const ROOT = path.join(import.meta.dirname, "..");
const OUT = path.join(ROOT, "public", "tree");
const REPO = "grindinggear/poe2-skilltree-export";
const UA = { "User-Agent": "poe2-coach-gen-tree" };

const sources = fs.readFileSync(path.join(ROOT, "crates", "coach-core", "data", "SOURCES.md"), "utf8");
const commit = sources.match(new RegExp(`${REPO}/([0-9a-f]{40})/`))?.[1];
if (!commit) throw new Error(`SOURCES.md names no ${REPO} commit`);
const raw = (file) => `https://raw.githubusercontent.com/${REPO}/${commit}/${file}`;

async function get(file) {
  const r = await fetch(raw(file), { headers: UA });
  if (!r.ok) throw new Error(`${r.status} ${raw(file)}`);
  return Buffer.from(await r.arrayBuffer());
}
const json = async (file) => JSON.parse((await get(file)).toString("utf8"));

const SHEETS = { skills: "assets/skills", skillsDisabled: "assets/skills-disabled", frame: "assets/frame" };

const tree = await json("data.json");
const sheetMeta = {};
for (const [key, base] of Object.entries(SHEETS)) sheetMeta[key] = await json(`${base}.json`);

// One table for names, stats and nothing else, so repeated small-node text is stored once.
// The export marks some words for the game's own text renderer, as in "<underline>{Keeper of the Flame}": keep the words.
const strings = [];
const stringIndex = new Map();
const str = (text) => {
  const s = text.replace(/<[^<>]*>\{([^{}]*)\}/g, "$1");
  if (!stringIndex.has(s)) {
    stringIndex.set(s, strings.length);
    strings.push(s);
  }
  return stringIndex.get(s);
};

const rects = [];
const rectIndex = new Map();
function rect(sheet, key) {
  const f = sheetMeta[sheet].frames[key]?.frame;
  if (!f) return -1;
  const k = `${sheet}|${key}`;
  if (!rectIndex.has(k)) {
    rectIndex.set(k, rects.length);
    rects.push([f.x, f.y, f.w, f.h]);
  }
  return rectIndex.get(k);
}

function kind(n) {
  if (n.ascendancyId) return n.isAscendancyStart ? "ascStart" : n.isNotable ? "ascNotable" : "ascSmall";
  if (n.classStartIndex) return "start";
  if (n.isMastery) return "mastery";
  if (n.isJewelSocket) return "jewel";
  if (n.isKeystone) return "keystone";
  if (n.isNotable) return "notable";
  return "small";
}
const ICON_PREFIX = { small: "normal", notable: "notable", keystone: "keystone", ascSmall: "normal", ascNotable: "notable" };

// [id, hash, x, y, kind, name, stats, iconActive, iconInactive, ascendancy, needsAscendancy]
const nodes = [];
const indexOfHash = new Map();
for (const [hash, n] of Object.entries(tree.nodes)) {
  if (!n.id || n.x === undefined) continue;
  const k = kind(n);
  const prefix = ICON_PREFIX[k];
  indexOfHash.set(hash, nodes.length);
  nodes.push([
    n.id,
    Number(hash),
    Math.round(n.x * 10) / 10,
    Math.round(n.y * 10) / 10,
    k,
    str(n.name ?? ""),
    (n.stats ?? []).map(str),
    prefix ? rect("skills", `${prefix}Active:${n.icon}`) : -1,
    prefix ? rect("skillsDisabled", `${prefix}Inactive:${n.icon}`) : -1,
    n.ascendancyId ?? null,
    n.unlockConstraint?.ascendancy ?? null,
  ]);
}

// Edges of the main tree, with the circle centre when the export draws the link as an arc.
const onMainTree = (n) => n && !n.ascendancyId && !n.isMastery && n.x !== undefined;
function arcCentre(a, b) {
  const na = tree.nodes[a];
  const nb = tree.nodes[b];
  const c = na.connections?.find((c) => c.to === b) ?? nb.connections?.find((c) => c.to === a);
  if (c?.orbit && c.orbitX !== undefined) return [c.orbitX, c.orbitY];
  if (!c && na.group === nb.group && na.orbit === nb.orbit && na.orbit > 0) {
    const g = tree.groups[na.group];
    return [g.x, g.y];
  }
  return null;
}
const edges = [];
const seen = new Set();
for (const [a, n] of Object.entries(tree.nodes)) {
  if (!onMainTree(n)) continue;
  for (const b of n.out ?? []) {
    const m = tree.nodes[b];
    if (!onMainTree(m)) continue;
    const key = [a, b].sort().join("-");
    if (seen.has(key)) continue;
    seen.add(key);
    const centre = arcCentre(a, b);
    const hidden = n.hideConnection || m.hideConnection ? 1 : 0;
    const e = [indexOfHash.get(a), indexOfHash.get(b), hidden];
    if (centre) e.push(Math.round(centre[0] * 10) / 10, Math.round(centre[1] * 10) / 10);
    edges.push(e);
  }
}

const classes = tree.classes.map((c, i) => ({
  name: c.name,
  start: Object.values(tree.nodes).find((n) => n.classStartIndex?.includes(i))?.id ?? null,
  // Unreleased ascendancies have no id in the export.
  ascendancies: (c.ascendancies ?? []).map((a) => a.id).filter(Boolean),
}));

const FRAMES = {
  small: ["frame:PSSkillFrame", "frame:PSSkillFrameHighlighted", "frame:PSSkillFrameActive"],
  notable: ["frame:NotableFrameUnallocated", "frame:NotableFrameCanAllocate", "frame:NotableFrameAllocated"],
  keystone: ["frame:KeystoneFrameUnallocated", "frame:KeystoneFrameCanAllocate", "frame:KeystoneFrameAllocated"],
  jewel: ["frame:JewelFrameUnallocated", "frame:JewelFrameCanAllocate", "frame:JewelFrameAllocated"],
  ascSmall: ["frame:AscendancyFrameNormalUnallocated", "frame:AscendancyFrameNormalCanAllocate", "frame:AscendancyFrameNormalAllocated"],
  ascNotable: ["frame:AscendancyFrameNotableUnallocated", "frame:AscendancyFrameNotableCanAllocate", "frame:AscendancyFrameNotableAllocated"],
};
const frames = Object.fromEntries(Object.entries(FRAMES).map(([k, keys]) => [k, keys.map((key) => rect("frame", key))]));
if (Object.values(frames).flat().includes(-1)) throw new Error("a frame sprite is missing from frame.json");

const main = nodes.filter((n) => !["ascSmall", "ascNotable", "ascStart", "mastery"].includes(n[4]));
const bounds = {
  minX: Math.min(...main.map((n) => n[2])),
  maxX: Math.max(...main.map((n) => n[2])),
  minY: Math.min(...main.map((n) => n[3])),
  maxY: Math.max(...main.map((n) => n[3])),
};
if (nodes.length < 4000 || edges.length < 4000) throw new Error(`suspicious counts: ${nodes.length} nodes, ${edges.length} edges`);

const sheetSizes = Object.fromEntries(Object.entries(sheetMeta).map(([k, m]) => [k, { ...m.meta.size, scale: Number(m.meta.scale) }]));

const out = { commit, sheets: sheetSizes, rects, frames, classes, bounds, strings, nodes, edges };

fs.mkdirSync(OUT, { recursive: true });
fs.writeFileSync(path.join(OUT, "tree.json"), JSON.stringify(out));
// Rust counts off-plan nodes too. Keep its start exclusions tied to the drawn tree.
const starts = [...new Set(classes.map((c) => c.start).filter(Boolean))];
fs.writeFileSync(path.join(ROOT, "crates", "coach-core", "data", "class-starts.txt"), starts.join("\n") + "\n");
const images = { skills: "skills.webp", skillsDisabled: "skills-disabled.webp", frame: "frame.webp" };
for (const [key, file] of Object.entries(images)) {
  fs.writeFileSync(path.join(OUT, file), await get(`${SHEETS[key]}.webp`));
}

// Class pictures for the character screens: one sheet per base class, its round pictures in the export's order
// (the base class first, then the ascendancies). class-art.json names each class's file and where each picture
// is, so the screens never guess a file name. Classes the export draws no picture for are left out.
const classArt = {};
for (const { name } of tree.classes) {
  const base = `assets/background-${name.toLowerCase()}`;
  let meta;
  try {
    meta = await json(`${base}.json`);
  } catch (e) {
    if (String(e.message).startsWith("404 ")) continue;
    throw e;
  }
  const frames = Object.entries(meta.frames)
    .map(([key, { frame: f }]) => [Number(key.match(/Class(\d+)$/)?.[1]), [f.x, f.y, f.w, f.h]])
    .sort((a, b) => a[0] - b[0]);
  if (frames.some(([n], i) => n !== i)) throw new Error(`${base}.json: the pictures are not Class0..ClassN`);
  const file = `background-${name.toLowerCase()}.webp`;
  fs.writeFileSync(path.join(OUT, file), await get(`${base}.webp`));
  classArt[name] = { file, size: [meta.meta.size.w, meta.meta.size.h], frames: frames.map(([, r]) => r) };
}
if (!classArt.Monk) throw new Error("the export has no class pictures");
// { commit, classes: { Monk: { file, size: [w, h], frames: [[x, y, w, h], …] } } }, one class a line.
const artLines = Object.entries(classArt).map(([name, art]) => `  ${JSON.stringify(name)}: ${JSON.stringify(art)}`);
fs.writeFileSync(
  path.join(OUT, "class-art.json"),
  `{\n "commit": ${JSON.stringify(commit)},\n "classes": {\n${artLines.join(",\n")}\n }\n}\n`,
);
fs.writeFileSync(
  path.join(OUT, "SOURCES.md"),
  [
    "# 패시브 트리 그림 출처",
    "",
    "`node tools/gen-tree.mjs`로 만든다. 직접 고치지 않는다.",
    "",
    `- ${raw("data.json")}`,
    `- ${raw("assets/skills.webp")}, skills-disabled.webp, frame.webp (같은 커밋)`,
    `- 직업 그림 ${Object.keys(classArt).length}개(같은 커밋의 assets/): ${Object.values(classArt).map((a) => a.file).join(", ")}`,
    "  - 직업 → 파일 이름과 그림 자리는 class-art.json에 있다. 한 파일의 둥근 그림은 기본 직업, 전직 순서다.",
    "",
    `생성: ${new Date().toISOString()} · 노드 ${nodes.length}개, 연결 ${edges.length}개`,
    "",
  ].join("\n"),
);
console.log(`tree ${commit.slice(0, 7)}: nodes ${nodes.length}, edges ${edges.length}, strings ${strings.length}`);
