import type { GearToast as Toast } from "../shared/gear";

// The overlay's own good and bad colours (overlay.css .orb-call), and the 내 장비 tab's "due" amber.
const GOOD = "#9ad49a";
const BAD = "#f09a8a";
const DUE = "#f0b862";

/**
 * The small toast over the game after a sync or when it is time to sync again (SyncStates canvas): six seconds,
 * top right, nothing to press, so it never takes the game's input.
 */
export function GearToast({ toast }: { toast: Toast }) {
  if (toast.kind === "nudge") {
    return (
      <div className="card" role="status">
        <p className="card-note" style={{ color: DUE }}>
          ● {toast.nudge.titleKo}
        </p>
        <p className="card-title">{toast.nudge.lineKo}</p>
        <p className="card-body">{toast.nudge.hintKo}</p>
      </div>
    );
  }
  return (
    <div className="card" role="status">
      <p className="card-note" style={{ color: GOOD }}>
        ● 동기화했어요
      </p>
      <p className="card-title">{toast.titleKo}</p>
      {toast.lines.length > 0 && (
        <p className="card-body">
          {toast.lines.map((l, i) => (
            <span key={l.partKo}>
              {i > 0 && <br />}
              {l.partKo}{" "}
              <span style={{ color: l.bad ? BAD : GOOD, fontWeight: 700 }}>{l.shortKo}</span>
            </span>
          ))}
        </p>
      )}
      <p className="card-note">자세한 건 보조창 › 내 장비</p>
    </div>
  );
}
