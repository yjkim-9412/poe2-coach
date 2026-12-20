import { tx } from "../shared/i18n";
import { useEffect, useState } from "react";
import { api, errorText, type HotkeyStatus } from "../shared/api";

/** Registration is only active inside the game. Keep the last result readable after Alt+Tab. */
export function HotkeyPanel() {
  const [status, setStatus] = useState<HotkeyStatus | null>(null);
  const [error, setError] = useState("");
  useEffect(() => {
    let done = false;
    let timer: number | undefined;
    async function refresh() {
      try {
        const value = await api.hotkeyStatus();
        if (!done) {
          setStatus(value);
          setError("");
        }
      } catch (e) {
        if (!done) setError(errorText(e));
      }
      if (!done) timer = window.setTimeout(refresh, 1500);
    }
    void refresh();
    return () => {
      done = true;
      window.clearTimeout(timer);
    };
  }, []);

  if (error) return <p className="message error">{error}</p>;
  return status ? <HotkeyDetails status={status} /> : null;
}

export function HotkeyDetails({ status }: { status: HotkeyStatus }) {
  const mismatch = status.gameElevated === true && status.coachElevated === false;
  const tried = status.registered.length > 0 || status.failures.length > 0;
  return (
    <div className={mismatch || status.failures.length ? "panel warn small" : "panel small"}>
      <p className="head">
        {status.inFront ? tx("hotkeys.gameActive") : tx("hotkeys.standby")} · {status.hidden ? tx("hotkeys.overlayHidden") : tx("hotkeys.overlayOn")}
      </p>
      <p className="line">
        {tried
          ? tx("hotkeys.registered", { keys: status.registered.join(", ") || tx("app.none") })
          : tx("hotkeys.idleHint")}
      </p>
      {status.failures.map((failure) => (
        <details key={failure}>
          <summary className="message error">{failure.split(" · ")[0]}</summary>
          <p className="line">{failure}</p>
        </details>
      ))}
      {status.failures.length > 0 && (
        <p>{tx("hotkeys.conflictHint")}</p>
      )}
      {mismatch && (
        <p>
          {tx("hotkeys.elevationWarning")}

        </p>
      )}
      <p className="line">{tx("hotkeys.lastPress", { value: status.lastPress ?? tx("app.none") })}</p>
      {status.lastEval && <p className="line">{tx("hotkeys.lastEval", { value: status.lastEval })}</p>}
    </div>
  );
}
