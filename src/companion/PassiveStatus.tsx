import { tx } from "../shared/i18n";
import type { Marks } from "../shared/types";

export function PassiveStatus({ marks }: { marks: Marks }) {
  const p = marks.passive;
  if (!p) return null;
  return (
    <div className="passive-status small" role="status">
      <p>
        <strong>{p.warning ? tx("passiveStatus.warning") : p.watching ? tx("passiveStatus.watching") : tx("passiveStatus.waiting")}</strong>
        {p.imported && (marks.character?.level ? " · " + tx("passiveStatus.pobLevel", { level: marks.character.level }) : " · " + tx("passiveStatus.pobTree"))}
        {p.count > 0 && " · " + tx("passiveStatus.logCount", { count: p.count })}
        {p.latest && " · " + tx("passiveStatus.latest", { text: p.latest })}
        {p.time && ` (${p.time})`}
      </p>
      {p.warning ? <p className="message error">{p.warning}</p> : !p.watching ? (
        <p className="muted">{tx("passiveStatus.waitingHint")}</p>
      ) : !p.imported && (
        <p className="muted">{tx("passiveStatus.partialHint")}</p>
      )}
    </div>
  );
}
