import { tx } from "../shared/i18n";
import { useCallback, useEffect, useState } from "react";
import { api } from "../shared/api";
import { cardTitle, timeText, todayKey } from "../shared/format";
import type { HistoryLine } from "../shared/types";
import { useEvent } from "../shared/useEvent";

/** Today's cards and other events, newest first. */
export function ProgressTab() {
  const [lines, setLines] = useState<HistoryLine[]>([]);
  const refresh = useCallback(() => void api.listEvents(todayKey()).then((l) => setLines([...l].reverse())), []);

  useEffect(refresh, [refresh]);
  useEvent("history-changed", refresh);

  return (
    <section className="section">
      <h2>{tx("progress.heading")}</h2>
      {lines.length === 0 && <p className="muted">{tx("progress.empty")}</p>}
      <div className="list">
        {lines.map((l, i) => (
          <div key={i} className="panel">
            <p className="head">
              {l.event.card ? cardTitle(l.event.card) : l.event.kind}
            </p>
            <p className="line">{timeText(l.at)}</p>
          </div>
        ))}
      </div>
    </section>
  );
}
