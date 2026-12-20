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
  const time = sync?.at && new Date(sync.at * 1000).toLocaleString("ko-KR", {
    month: "numeric", day: "numeric", hour: "2-digit", minute: "2-digit", hour12: false,
  });
  return (
    <div className="gem-sync-status small" role="status">
      <div>
        {sync?.at ? <strong>장착 젬 반영 · 스킬 {sync.skills}개 · 보조 연결 {sync.links}개</strong> : <strong>장착 젬 동기화</strong>}
        {time && <span className="muted"> · {sync?.level ? `Lv.${sync.level} · ` : ""}{time}</span>}
        <p className="muted">{onRefresh
          ? "내 캐릭터 PoB 코드를 복사해 젬만 갱신할 수 있어요. 체크를 풀면 다음 동기화까지 다시 안내해요."
          : "내 장비를 동기화하면 캐릭터 코드나 연결한 XML의 장착 젬도 함께 반영해요."}</p>
        {(message || sync?.warning) && <p className="message error">{message || sync?.warning}</p>}
      </div>
      {onRefresh && <button type="button" disabled={busy} onClick={() => void refresh()}>{busy ? "확인 중…" : "젬만 동기화"}</button>}
    </div>
  );
}
