import { tx } from "../shared/i18n";
import type { GearToast as Toast } from "../shared/gear";
import { AlertLine } from "./Alert";
import type { Lifetime } from "./Countdown";

// The overlay's own good and bad colours (overlay.css .orb-call), and the 내 장비 tab's "due" amber.
const GOOD = "#9ad49a";
const BAD = "#f09a8a";
const DUE = "#f0b862";

/**
 * The one-line alert over the game after a sync or when it is time to sync again: six seconds, nothing to press, so
 * it never takes the game's input. A worse part comes first; the rest is in the coach window's 내 장비 tab.
 */
export function GearToast({ toast, life }: { toast: Toast; life?: Lifetime }) {
  if (toast.kind === "nudge") {
    return (
      <AlertLine mark="dot" head={toast.nudge.titleKo} color={DUE} life={life} label={tx("overlay.gearToast.ariaLabel")}>
        {toast.nudge.lineKo}
      </AlertLine>
    );
  }
  const line = toast.lines.find((l) => l.bad) ?? toast.lines[0];
  const more = toast.lines.length - 1;
  return (
    <AlertLine mark="dot" head={tx("overlay.gearToast.syncedHead")} color={GOOD} life={life} label={tx("overlay.gearToast.ariaLabel")}>
      {line ? (
        <>
          {line.partKo} <span style={{ color: line.bad ? BAD : GOOD, fontWeight: 700 }}>{line.shortKo}</span>
          {more > 0 && " " + tx("overlay.gearToast.more", { count: more })}
        </>
      ) : toast.titleKo}
    </AlertLine>
  );
}
