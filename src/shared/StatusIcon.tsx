import type { ReactNode } from "react";
import type { AccountState } from "./format";

/** The drawn part of each state, on a 24-unit grid in the compass icon's line style. */
const SHAPES: Record<AccountState, ReactNode> = {
  ok: <path d="M5 12.5 9.5 17 19 7.5" />,
  signIn: (
    <>
      <rect x="5" y="11" width="14" height="9" rx="2" />
      <path d="M8.5 11V8a3.5 3.5 0 0 1 7 0v3" />
    </>
  ),
  usedUp: <path d="M7 3h10M7 21h10M8 3v3l4 6-4 6v3M16 3v3l-4 6 4 6v3" />,
  missing: (
    <>
      <circle cx="12" cy="12" r="9" />
      <path d="M8 12h8" />
    </>
  ),
  unknown: (
    <>
      <circle cx="12" cy="12" r="9" />
      <path d="M9.6 9.4a2.5 2.5 0 1 1 3.4 2.4c-.6.3-1 .8-1 1.5v.4M12 17h.01" />
    </>
  ),
  checking: <path d="M12 3a9 9 0 1 0 9 9" />,
};

/** An AI's state as a small line icon; its color comes from the `state-*` class. */
export function StatusIcon({ state, size = 14 }: { state: AccountState; size?: number }) {
  return (
    <svg aria-hidden="true" className={`status-icon state-${state}`} width={size} height={size} viewBox="0 0 24 24" fill="none"
      stroke="currentColor" strokeWidth="2.2" strokeLinecap="round" strokeLinejoin="round">
      {SHAPES[state]}
    </svg>
  );
}
