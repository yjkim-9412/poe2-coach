import { tx, dateLocale } from "../shared/i18n";
import { useState } from "react";
import type { GemSync } from "../shared/types";
import { api, errorText } from "../shared/api";

export function GemSyncStatus({ sync, onRefresh }: { sync?: GemSync; onRefresh?: () => Promise<void> }) {
  const [busy, setBusy] = useState(false);
  const [message, setMessage] = useState<string | null>(null);
  const refresh = async () => {
    if (!onRefresh || busy) return;
    setBusy(true);
    setMessage(null);
    try {
      await api.syncCharacterGems();
      await onRefresh();
    } catch (error) {
      setMessage(errorText(error));
    } finally {
      setBusy(false);
    }
  };
  const time = sync?.at && new Date(sync.at * 1000).toLocaleString(dateLocale(), {
    month: "numeric", day: "numeric", hour: "2-digit", minute: "2-digit", hour12: false,
  });
  return (
    <div className="gem-sync-status small" role="status">
      <div>
        {sync?.at ? <strong>{tx("gemSyncStatus.synced", { skills: sync.skills, links: sync.links })}</strong> : <strong>{tx("gemSyncStatus.idle")}</strong>}
        {time && <span className="muted"> · {sync?.level ? tx("overlay.alert.levelUpHead", { level: sync.level }) + " · " : ""}{time}</span>}
        <p className="muted">{onRefresh
          ? tx("gemSyncStatus.buildTabHint")
          : tx("gemSyncStatus.gearTabHint")}</p>
        {(message || sync?.warning) && <p className="message error">{message || sync?.warning}</p>}
      </div>
      {onRefresh && <button type="button" disabled={busy} onClick={() => void refresh()}>{busy ? tx("gemSyncStatus.checking") : tx("gemSyncStatus.syncButton")}</button>}
    </div>
  );
}
