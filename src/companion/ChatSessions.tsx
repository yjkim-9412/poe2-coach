import { tx, dateLocale } from "../shared/i18n";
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

const sessionDateFormat = () => new Intl.DateTimeFormat(dateLocale(), {
  year: "2-digit", month: "2-digit", day: "2-digit", hour: "2-digit", minute: "2-digit", hour12: false,
});

export function ChatSessions({ index, busy, hasTurns, confirming, onConfirm, onSelect, onDelete }: Props) {
  const { active, sessions, warning } = index;
  const date = sessionDateFormat();
  return (
    <>
      <div className="chat-sessions">
        <label htmlFor="chat-session" className="muted small">{tx("chat.sessions.label", { count: sessions.length })}</label>
        <select id="chat-session" disabled={busy || confirming || sessions.length === 0}
          value={active ?? ""} onChange={(e) => onSelect(Number(e.target.value))}>
          {active === null && <option value="" disabled>{tx("chat.sessions.newChat")}</option>}
          {sessions.map((s) => (
            <option key={s.id} value={s.id}>
              {tx("chat.sessions.option", { title: s.title, count: s.count, date: date.format(s.updatedAt), id: s.id })}
            </option>
          ))}
        </select>
        <button type="button" disabled={busy || confirming || !hasTurns} onClick={() => onSelect(null)}>{tx("chat.sessions.newChat")}</button>
        <button type="button" disabled={busy || confirming || active === null} onClick={() => onConfirm(true)}>{tx("app.delete")}</button>
      </div>
      {confirming && active !== null && (
        <div role="group" aria-label={tx("chat.sessions.confirmAria")} className="chat-confirm">
          <span>{tx("chat.sessions.confirmText")}</span>
          <button type="button" disabled={busy} onClick={() => onConfirm(false)}>{tx("app.cancel")}</button>
          <button type="button" disabled={busy} onClick={() => onDelete(active)}>{tx("chat.sessions.confirmDelete")}</button>
        </div>
      )}
      {warning && <p className="message error" role="alert">{warning}</p>}
    </>
  );
}
