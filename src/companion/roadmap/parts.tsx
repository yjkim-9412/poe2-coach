// Small pieces the 패시브 로드맵 views share: node icons from the official sprite sheets, count-up.

import { useEffect, useState } from "react";
import { TREE_BASE, type Rect, type SheetName, type TreeData, type TreeNode } from "../../shared/tree";

const SHEET_FILES: Record<SheetName, string> = {
  skills: "skills.webp",
  skillsDisabled: "skills-disabled.webp",
  frame: "frame.webp",
};

export function sheetUrl(sheet: SheetName): string {
  return `${TREE_BASE}${SHEET_FILES[sheet]}`;
}

/** 0 not taken, 1 can be taken next, 2 taken: the game's three frame looks. */
export type NodeLook = 0 | 1 | 2;

function Sprite({ tree, sheet, rect, k, style }: { tree: TreeData; sheet: SheetName; rect: Rect; k: number; style: React.CSSProperties }) {
  const size = tree.sheets[sheet];
  return (
    <span
      style={{
        position: "absolute",
        width: rect[2] * k,
        height: rect[3] * k,
        backgroundImage: `url(${sheetUrl(sheet)})`,
        backgroundSize: `${size.w * k}px ${size.h * k}px`,
        backgroundPosition: `${-rect[0] * k}px ${-rect[1] * k}px`,
        backgroundRepeat: "no-repeat",
        ...style,
      }}
    />
  );
}

/** A node as the game draws it: icon inside its frame, `size` pixels wide. */
export function NodeIcon({ tree, node, look, size }: { tree: TreeData; node: TreeNode; look: NodeLook; size: number }) {
  const frame = tree.frames[node.kind]?.[look];
  const icon = look === 0 ? node.iconOff : node.iconOn;
  if (!frame) return <span className="node-icon blank" style={{ width: size, height: size }} aria-hidden="true" />;
  const k = size / frame[2];
  const h = frame[3] * k;
  return (
    <span className="node-icon" style={{ width: size, height: h }} aria-hidden="true">
      {icon && (
        <Sprite
          tree={tree}
          sheet={look === 0 ? "skillsDisabled" : "skills"}
          rect={icon}
          k={k}
          style={{ left: (size - icon[2] * k) / 2, top: (h - icon[3] * k) / 2, borderRadius: "50%" }}
        />
      )}
      <Sprite tree={tree} sheet="frame" rect={frame} k={k} style={{ left: 0, top: 0 }} />
    </span>
  );
}

const reducedMotion = () => window.matchMedia?.("(prefers-reduced-motion: reduce)").matches ?? false;

/** Count Up: 0 → 1 over 0.9 s, easing out; 1 at once when the system asks for less motion. */
export function useCountUp(key: unknown): number {
  const [t, setT] = useState(() => (reducedMotion() ? 1 : 0));
  useEffect(() => {
    if (reducedMotion()) {
      setT(1);
      return;
    }
    setT(0);
    let raf = 0;
    const t0 = performance.now();
    const step = (now: number) => {
      const p = Math.min(1, (now - t0) / 900);
      setT(1 - (1 - p) ** 3);
      if (p < 1) raf = requestAnimationFrame(step);
    };
    raf = requestAnimationFrame(step);
    // Hidden windows get no animation frames; end on time anyway.
    const done = setTimeout(() => setT(1), 1600);
    return () => {
      cancelAnimationFrame(raf);
      clearTimeout(done);
    };
  }, [key]);
  return t;
}
