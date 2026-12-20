import type { CSSProperties } from "react";

/** When a card closes by itself: its lifetime and when that started (performance.now()). */
export interface Lifetime {
  seconds: number;
  since: number;
}

/**
 * A 2px bar along the card's bottom edge that empties as the card's time runs out. The delay is worked out at each
 * render, so a card shown again after the overlay was hidden picks up where its time really is.
 */
export function Countdown({ seconds, since }: Lifetime) {
  const elapsed = Math.max(0, (performance.now() - since) / 1000);
  const style = { "--seconds": `${seconds}s`, "--elapsed": `${-elapsed}s` } as CSSProperties;
  return <span className="countdown" aria-hidden="true" style={style} />;
}
