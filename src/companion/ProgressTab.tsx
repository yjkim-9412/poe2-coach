import { useCallback, useEffect, useState } from "react";
import { api, onEvent } from "../shared/api";
import { cardTitle, todayKey } from "../shared/format";
import type { HistoryLine } from "../shared/types";

function time(at: string): string {
  const d = new Date(at);
  return Number.isNaN(d.getTime()) ? "" : d.toLocaleTimeString("ko-KR", { hour: "2-digit", minute: "2-digit" });
}

/** Today's cards and other events, newest first. */
export function ProgressTab() {
  const [lines, setLines] = useState<HistoryLine[]>([]);
  const refresh = useCallback(() => void api.listEvents(todayKey()).then((l) => setLines([...l].reverse())), []);

  useEffect(() => {
    refresh();
    const stop = onEvent("progress-changed", refresh);
    return () => void stop.then((s) => s());
  }, [refresh]);

  return (
    <section className="section">
      <h2>오늘 있었던 일</h2>
      {lines.length === 0 && <p className="muted">아직 기록이 없어요. 게임을 하면 레벨업, 새 막, 반복 사망이 여기에 쌓여요.</p>}
      <div className="list">
        {lines.map((l, i) => (
          <div key={i} className="panel">
            <p className="head">
              {l.event.card ? cardTitle(l.event.card) : l.event.kind}
            </p>
            <p className="line">{time(l.at)}</p>
          </div>
        ))}
      </div>
    </section>
  );
}
