import { useState, type CSSProperties, type ReactNode } from "react";

/**
 * A picture from GGG's image server, fitted inside its box. When there is none, or it fails to load (no network),
 * the screen's own `fallback` shape shows instead.
 */
export function GameArt({
  src,
  fallback,
  className = "",
  size,
  style,
}: {
  src: string | null;
  fallback: ReactNode;
  className?: string;
  /** A square box this many pixels wide; without it, CSS sizes the picture. */
  size?: number;
  style?: CSSProperties;
}) {
  const [failed, setFailed] = useState<string | null>(null);
  if (!src || failed === src) return <>{fallback}</>;
  return (
    <img
      className={`game-art ${className}`}
      src={src}
      alt=""
      aria-hidden="true"
      width={size}
      height={size}
      style={size ? { objectFit: "contain", ...style } : style}
      draggable={false}
      loading="lazy"
      referrerPolicy="no-referrer"
      onError={() => setFailed(src)}
    />
  );
}
