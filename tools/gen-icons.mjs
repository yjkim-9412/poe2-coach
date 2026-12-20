// Regenerates public/icons/ — where each item and gem picture lives on GGG's image server (web.poecdn.com).
// Source: Exiled Exchange 2's Korean item list (MIT), at the commit crates/coach-core/data/SOURCES.md names, so the
// names match items.json. Only the addresses are kept; no picture is downloaded or shipped with the app.
// Run: node tools/gen-icons.mjs
import fs from "node:fs";
import path from "node:path";
import { raw, text } from "./lib.mjs";

const ROOT = path.join(import.meta.dirname, "..");
const OUT = path.join(ROOT, "public", "icons");
const REPO = "Kvan7/Exiled-Exchange-2";
const FILE = "renderer/public/data/ko/items.ndjson";
const HOST = "https://web.poecdn.com/gen/image/";

const sources = fs.readFileSync(path.join(ROOT, "crates", "coach-core", "data", "SOURCES.md"), "utf8");
const sha = sources.match(new RegExp(`${REPO}/([0-9a-f]{40})/`))?.[1];
if (!sha) throw new Error(`SOURCES.md names no ${REPO} commit`);

const items = (await text(raw(REPO, sha, FILE)))
  .split("\n")
  .filter((l) => l.trim())
  .map((l) => JSON.parse(l));

const table = { urls: [], base: {}, unique: {}, gem: {} };
const urlIndex = new Map();
const KIND = { ITEM: "base", UNIQUE: "unique", GEM: "gem" };
let kept = 0;
let without = 0;
for (const item of items) {
  const kind = KIND[item.namespace];
  if (!kind) continue;
  if (!item.icon?.startsWith(HOST)) {
    without++;
    continue;
  }
  const url = item.icon.slice(HOST.length);
  if (!urlIndex.has(url)) {
    urlIndex.set(url, table.urls.length);
    table.urls.push(url);
  }
  // The first entry with a picture wins when two share a name.
  for (const name of [item.refName, item.name]) if (name && !(name in table[kind])) table[kind][name] = urlIndex.get(url);
  kept++;
}

fs.mkdirSync(OUT, { recursive: true });
fs.writeFileSync(path.join(OUT, "icons.json"), JSON.stringify(table));
const count = (kind) => items.filter((i) => KIND[i.namespace] === kind).length;
fs.writeFileSync(
  path.join(OUT, "SOURCES.md"),
  `# 아이템·젬 그림 주소 출처

\`node tools/gen-icons.mjs\`로 만든다. 직접 고치지 않는다.

- ${raw(REPO, sha, FILE)} (Exiled Exchange 2, MIT)
- 그림 자체는 GGG 이미지 서버(${HOST})에 있고, 화면이 보여 줄 때 거기서 불러온다. 앱에는 주소만 담는다.

생성: ${new Date().toISOString()} · 그림 있는 항목 ${kept}개(베이스 ${count("base")}·고유 ${count("unique")}·젬 ${count("gem")} 중), 그림 없는 항목 ${without}개, 서로 다른 그림 ${table.urls.length}장
`,
);
console.log(`icons: ${kept} with a picture, ${without} without, ${table.urls.length} pictures`);
