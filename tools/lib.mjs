// Shared by the data scripts: fetching files at a pinned commit, and keeping each script's own part
// of crates/coach-core/data/SOURCES.md.
import fs from "node:fs";

const UA = { "User-Agent": "poe2-coach-gen-data" };

export async function text(url) {
  const r = await fetch(url, { headers: UA });
  if (!r.ok) throw new Error(`${r.status} ${url}`);
  return r.text();
}

/** The latest commit that touched `path` in a GitHub `repo` ("owner/name"). */
export async function commitOf(repo, path) {
  const j = JSON.parse(await text(`https://api.github.com/repos/${repo}/commits?path=${encodeURIComponent(path)}&per_page=1`));
  return { sha: j[0].sha, date: j[0].commit.committer.date };
}

/** A file at the exact commit SOURCES.md names, not whatever HEAD is by then. */
export const raw = (repo, sha, path) => `https://raw.githubusercontent.com/${repo}/${sha}/${path}`;

/** `fn` over `items` with at most `limit` running at once (to stay polite to one site); results in order. */
export async function mapLimit(items, limit, fn) {
  const out = new Array(items.length);
  let next = 0;
  const worker = async () => {
    while (next < items.length) {
      const i = next++;
      out[i] = await fn(items[i], i);
    }
  };
  await Promise.all(Array.from({ length: Math.min(limit, items.length) }, worker));
  return out;
}

/**
 * Replaces the part of SOURCES.md from the line `head` to the next `## ` heading, or adds it at the end,
 * so each script's part survives the others' runs.
 */
export function writeSourcesSection(file, head, body) {
  const old = fs.existsSync(file) ? fs.readFileSync(file, "utf8") : "";
  const at = old.startsWith(head) ? 0 : old.indexOf("\n" + head) + 1;
  const found = at > 0 || old.startsWith(head);
  const next = found ? old.indexOf("\n## ", at + head.length) : -1;
  const before = found ? old.slice(0, at) : old;
  const after = next < 0 ? "" : old.slice(next + 1);
  const parts = [before, body, after].map((p) => p.trim()).filter(Boolean);
  fs.writeFileSync(file, parts.join("\n\n") + "\n");
}
