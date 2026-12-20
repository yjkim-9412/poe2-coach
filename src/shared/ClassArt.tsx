// A character's class picture (spec 6.7 "직업 그림"): one round picture out of the class's sheet in public/tree/
// (tools/gen-tree.mjs, from GGG's passive tree export). Small places show the figure only, the middle half of the
// circle; large places the whole circle. Without a picture, or when it cannot be loaded, the app's own emblem.

import { useEffect, useState } from "react";
import { TREE_BASE } from "./tree";
import type { ClassArt as Art } from "./types";

interface Sheet {
  file: string;
  size: [number, number];
  /** [x, y, w, h] of each round picture: the base class first, then the ascendancies. */
  frames: [number, number, number, number][];
}

type Sheets = Record<string, Sheet>;

let loading: Promise<Sheets | null> | null = null;

/** public/tree/class-art.json, read once; null when it cannot be read (the emblems show). */
function loadSheets(): Promise<Sheets | null> {
  loading ??= fetch(`${TREE_BASE}class-art.json`)
    .then((r) => (r.ok ? (r.json() as Promise<{ classes: Sheets }>) : null))
    .then((j) => j?.classes ?? null)
    .catch(() => null);
  return loading;
}

/** The figure's share of the circle a small place shows (the canvas's "그림 가운데 절반쯤"). */
const FIGURE = 0.5;

export function ClassArt({ art, size, whole = false }: { art: Art | null; size: number; whole?: boolean }) {
  const [sheets, setSheets] = useState<Sheets | null>(null);
  const [failed, setFailed] = useState<string | null>(null);
  useEffect(() => {
    if (!art) return;
    let live = true;
    void loadSheets().then((s) => live && setSheets(s));
    return () => {
      live = false;
    };
  }, [art]);

  const sheet = art && sheets?.[art.class];
  // An ascendancy the sheet has no picture for shows the base class.
  const frame = sheet && (sheet.frames[art.index] ?? sheet.frames[0]);
  const src = sheet ? `${TREE_BASE}${sheet.file}` : null;
  if (!sheet || !frame || !src || failed === src) return <ClassEmblem size={size} />;

  const [fx, fy, fw, fh] = frame;
  const part = whole ? 1 : FIGURE;
  const region = { x: fx + (fw * (1 - part)) / 2, y: fy + (fh * (1 - part)) / 2, w: fw * part };
  const scale = size / region.w;
  return (
    <span className={`class-art ${whole ? "whole" : "figure"}`} style={{ width: size, height: size }}>
      <img
        src={src}
        alt=""
        aria-hidden="true"
        draggable={false}
        style={{
          width: sheet.size[0] * scale,
          height: sheet.size[1] * scale,
          left: -region.x * scale,
          top: -region.y * scale,
        }}
        onError={() => setFailed(src)}
      />
    </span>
  );
}

/** The app's own emblem in a dashed circle, for a character without a picture. */
export function ClassEmblem({ size }: { size: number }) {
  const icon = Math.round(size * 0.45);
  return (
    <span className="class-art emblem" style={{ width: size, height: size }} aria-hidden="true">
      <svg width={icon} height={icon} viewBox="0 0 24 24" fill="none" stroke="#F2D29A" strokeWidth="1.8" strokeLinejoin="round">
        <path d="M12 2 L20 5 v6 c0 5-3.5 9-8 11 c-4.5-2-8-6-8-11 V5 z" />
        <path d="M12 7 v10 M8 11 h8" />
      </svg>
    </span>
  );
}
