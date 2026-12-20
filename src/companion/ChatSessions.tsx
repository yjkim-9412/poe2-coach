import type { ChatIndex } from "../shared/types";

interface Props {
  index: ChatIndex;
  busy: boolean;
  hasTurns: boolean;
  confirming: boolean;
  onConfirm: (value: boolean) => void;
  onSelect: (id: number | null) => void;
  onDelete: (id: number) => void;
}

const date = new Intl.DateTimeFormat("ko-KR", {
  year: "2-digit", month: "2-digit", day: "2-digit", hour: "2-digit", minute: "2-digit", hour12: false,
});

export function ChatSessions({ index, busy, hasTurns, confirming, onConfirm, onSelect, onDelete }: Props) {
  const { active, sessions, warning } = index;
  return (
    <>
      <div className="chat-sessions">
        <label htmlFor="chat-session" className="muted small">대화 기록 {sessions.length}</label>
        <select id="chat-session" disabled={busy || confirming || sessions.length === 0}
          value={active ?? ""} onChange={(e) => onSelect(Number(e.target.value))}>
          {active === null && <option value="" disabled>새 대화</option>}
          {sessions.map((s) => (
            <option key={s.id} value={s.id}>
              {s.title} · 질문 {s.count}개 · {date.format(s.updatedAt)} · #{s.id}
            </option>
          ))}
        </select>
        <button type="button" disabled={busy || confirming || !hasTurns} onClick={() => onSelect(null)}>새 대화</button>
        <button type="button" disabled={busy || confirming || active === null} onClick={() => onConfirm(true)}>삭제</button>
      </div>
      {confirming && active !== null && (
        <div role="group" aria-label="대화 삭제 확인" className="chat-confirm">
          <span>이 대화를 삭제할까요? 삭제한 기록은 복구할 수 없어요.</span>
          <button type="button" disabled={busy} onClick={() => onConfirm(false)}>취소</button>
          <button type="button" disabled={busy} onClick={() => onDelete(active)}>대화 삭제</button>
        </div>
      )}
      {warning && <p className="message error" role="alert">{warning}</p>}
    </>
  );
}
