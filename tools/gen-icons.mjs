// Regenerates public/icons/ — where each item and gem picture lives on GGG's image server (web.poecdn.com).
// Source: Exiled Exchange 2's Korean item list (MIT), at the commit crates/coach-core/data/SOURCES.md names, so the
// names match items.json. Only the addresses are kept; no picture is downloaded or shipped with the app.
// Gems also get the picture the game shows when one is chosen to be cut (the skill icon), from PoE2DB's gem lists:
// the item list only has the stone. Lineage supports are never cut, so they have the item picture alone.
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

const table = { urls: [], base: {}, unique: {}, gem: {}, cut: { urls: [], gem: {} } };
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

// Each gem of the lists, by its English and its Korean name. A page names a gem's picture more than once; the "4k" one is the sharpest.
const DB = "https://poe2db.tw";
const CUT_HOST = "https://cdn.poe2db.tw/image/";
const decode = (t) => t.replace(/&#0?39;/g, "'").replace(/&amp;/g, "&").trim();
const LISTS = ["Skill_Gems", "Support_Gems"];
const pages = await Promise.all(LISTS.flatMap((p) => ["us", "kr"].map((lang) => text(`${DB}/${lang}/${p}`))));
const cutUrl = new Map();
const cutName = new Map();
pages.forEach((html, i) => {
  const lang = i % 2 ? "kr" : "us";
  if (lang === "us") {
    for (const [, slug, url] of html.matchAll(/href="\/us\/([^"]+)"><img[^>]*? src="https:\/\/cdn\.poe2db\.tw\/image\/(art\/2dart\/skillicons\/[^"]+\.webp)"/gi)) {
      if (!cutUrl.has(slug) || (url.includes("/4k/") && !cutUrl.get(slug).includes("/4k/"))) cutUrl.set(slug, url);
    }
  }
  for (const [, slug, name] of html.matchAll(new RegExp(`href="/${lang}/([^"]+)">([^<>]+)</a>`, "g"))) {
    if (!cutName.has(slug + lang)) cutName.set(slug + lang, decode(name));
  }
});
const cutIndex = new Map();
for (const [slug, url] of [...cutUrl].sort(([a], [b]) => (a < b ? -1 : 1))) {
  if (!cutIndex.has(url)) {
    cutIndex.set(url, table.cut.urls.length);
    table.cut.urls.push(url);
  }
  for (const name of [cutName.get(slug + "us"), cutName.get(slug + "kr")]) if (name && !(name in table.cut.gem)) table.cut.gem[name] = cutIndex.get(url);
}
if (cutUrl.size < 800) throw new Error(`only ${cutUrl.size} gem icons: the PoE2DB page layout may have changed`);

fs.mkdirSync(OUT, { recursive: true });
fs.writeFileSync(path.join(OUT, "icons.json"), JSON.stringify(table));
const count = (kind) => items.filter((i) => KIND[i.namespace] === kind).length;
fs.writeFileSync(
  path.join(OUT, "SOURCES.md"),
  `# 아이템·젬 그림 주소 출처

\`node tools/gen-icons.mjs\`로 만든다. 직접 고치지 않는다.

- ${raw(REPO, sha, FILE)} (Exiled Exchange 2, MIT)
- 그림 자체는 GGG 이미지 서버(${HOST})에 있고, 화면이 보여 줄 때 거기서 불러온다. 앱에는 주소만 담는다.
- 젬을 새길 때 고르는 그림(스킬 아이콘)의 주소: ${LISTS.map((p) => `${DB}/us/${p}`).join(", ")} 와 한국어판. 그림은 ${CUT_HOST}에서 불러온다. 혈통 보조 젬은 새기지 않으므로 아이템 그림을 쓴다.

생성: ${new Date().toISOString()} · 그림 있는 항목 ${kept}개(베이스 ${count("base")}·고유 ${count("unique")}·젬 ${count("gem")} 중), 그림 없는 항목 ${without}개, 서로 다른 그림 ${table.urls.length}장 · 새기기 그림 있는 젬 ${cutUrl.size}개, 그림 ${table.cut.urls.length}장
`,
);
console.log(`icons: ${kept} with a picture, ${without} without, ${table.urls.length} pictures; ${cutUrl.size} gems with a cutting icon`);
