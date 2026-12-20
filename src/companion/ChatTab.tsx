import { useEffect, useRef, useState, type FormEvent, type KeyboardEvent } from "react";
import { api, errorText } from "../shared/api";
import { useEvent } from "../shared/useEvent";
import type { Source } from "../shared/types";

type Turn =
  | { role: "user"; text: string }
  | { role: "coach"; text: string; sources: Source[]; model: string }
  | { role: "error"; text: string };

const EXAMPLES = ["2막 보스 패턴 알려 주세요", "카오스 오브 써도 될까요?", "현재 레벨에서 뭘 준비해야 할까요?"];

function Sources({ sources }: { sources: Source[] }) {
  const [problem, setProblem] = useState<string | null>(null);
  if (sources.length === 0) return null;
  return (
    <div className="sources">
      <span>출처</span>
      {sources.map((s) => (
        <button key={s.url} type="button" className="link" title={s.url}
          onClick={() => api.openLink(s.url).then(() => setProblem(null), (e) => setProblem(errorText(e)))}>
          {s.title}
        </button>
      ))}
      {problem && <span className="message error">{problem}</span>}
    </div>
  );
}

/** "코치에게 묻기" (spec 6.7). Stays mounted while other tabs show, so an answer keeps streaming. */
export function ChatTab() {
  const [turns, setTurns] = useState<Turn[]>([]);
  /** The answer as it streams; null when none is on its way. */
  const [live, setLive] = useState<string | null>(null);
  const [draft, setDraft] = useState("");
  const log = useRef<HTMLDivElement>(null);
  const pending = live !== null;

  useEvent<string>("chat-delta", (t) => setLive((l) => (l === null ? null : l + t)));
  useEvent("chat-restart", () => setLive((l) => (l === null ? null : "")));

  useEffect(() => {
    log.current?.scrollTo({ top: log.current.scrollHeight });
  }, [turns, live]);

  const send = (question: string) => {
    const q = question.trim();
    if (!q || pending) return;
    setTurns((t) => [...t, { role: "user", text: q }]);
    setDraft("");
    setLive("");
    api.chatSend(q).then(
      (a) => {
        setTurns((t) => [...t, { role: "coach", text: a.text, sources: a.sources, model: a.model }]);
        setLive(null);
      },
      (e) => {
        setTurns((t) => [...t, { role: "error", text: errorText(e) }]);
        setLive(null);
      },
    );
  };

  const submit = (e: FormEvent) => {
    e.preventDefault();
    send(draft);
  };

  const onKey = (e: KeyboardEvent<HTMLTextAreaElement>) => {
    if (e.key === "Enter" && !e.shiftKey && !e.nativeEvent.isComposing) {
      e.preventDefault();
      send(draft);
    }
  };

  const clear = () => {
    void api.chatClear();
    setTurns([]);
  };

  return (
    <section className="section chat">
      <div className="chat-head">
        <h2>코치에게 묻기</h2>
        <button type="button" onClick={clear} disabled={pending || turns.length === 0}>
          새 대화
        </button>
      </div>
      <p className="muted small">
        선택한 빌드와 현재 레벨·지역, 오늘의 진행 기록, 최근 아이템 평가를 참고해 답변해요. 최신 정보는 POE2 자료 사이트(poe2db, poe2wiki, 공식
        사이트, maxroll, poe.ninja)에서만 찾아요. 대화는 앱을 끄면 지워져요.
      </p>
      <div className="chat-log" ref={log} aria-live="polite">
        {turns.length === 0 && !pending && (
          <div className="examples">
            {EXAMPLES.map((e) => (
              <button key={e} type="button" onClick={() => send(e)}>
                {e}
              </button>
            ))}
          </div>
        )}
        {turns.map((t, i) =>
          t.role === "coach" ? (
            <div key={i} className="bubble coach">
              <p>{t.text}</p>
              <Sources sources={t.sources} />
              <p className="model small muted">모델: {t.model}</p>
            </div>
          ) : (
            <div key={i} className={`bubble ${t.role}`}>
              <p>{t.text}</p>
            </div>
          ),
        )}
        {pending && (
          <div className="bubble coach">
            <p className={live ? undefined : "muted"}>{live || "답변을 작성하는 중…"}</p>
          </div>
        )}
      </div>
      <form className="chat-input" onSubmit={submit}>
        <label htmlFor="question" className="visually-hidden">
          질문
        </label>
        <textarea id="question" rows={2} value={draft} placeholder="무엇이든 물어보세요. Enter로 보내고 Shift+Enter로 줄을 바꿔요."
          onChange={(e) => setDraft(e.target.value)} onKeyDown={onKey} />
        <button type="submit" className="primary" disabled={pending || !draft.trim()}>
          보내기
        </button>
      </form>
    </section>
  );
}
