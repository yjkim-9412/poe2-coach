import { useEffect, useRef, useState, type FormEvent, type KeyboardEvent } from "react";
import { api, errorText } from "../shared/api";
import { AiLogo } from "../shared/AiLogo";
import { CompassIcon } from "../shared/CompassIcon";
import { accountLine, accountState, reasonText, shortName, skipNote } from "../shared/format";
import { StatusIcon } from "../shared/StatusIcon";
import { useEvent } from "../shared/useEvent";
import type { AccountView, ChatAi, Provider, Skip, Source } from "../shared/types";

type Turn =
  | { role: "user"; text: string }
  | { role: "coach"; text: string; sources: Source[]; model: string; provider: Provider; note: string | null }
  | { role: "error"; text: string; skips: Skip[]; retryWith: Provider | null; question: string }
  /** A line only the screen shows, such as "이제부터 Codex가 답해요". */
  | { role: "note"; text: string };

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

/** The chosen AI's state under the picker, so a signed-out pick shows before a question is sent. */
function ChosenLine({ ai, accounts }: { ai: ChatAi | null; accounts: AccountView[] }) {
  if (ai === null) return null;
  if (ai === "auto") return <p className="chat-ai-line small muted">자동: 쓸 수 있는 AI에게 Claude → Codex → agy 순서로 물어요.</p>;
  const a = accounts.find((x) => x.provider === ai);
  if (!a) return null;
  const state = accountState(a);
  return (
    <p className="chat-ai-line small">
      <StatusIcon state={state} size={12} />
      {a.label}: {accountLine(a)}
    </p>
  );
}

/** "코치에게 묻기" (spec 6.7). Stays mounted while other tabs show, so an answer keeps streaming. */
export function ChatTab() {
  const [turns, setTurns] = useState<Turn[]>([]);
  /** The answer as it streams; null when none is on its way. */
  const [live, setLive] = useState<string | null>(null);
  const [draft, setDraft] = useState("");
  /** `null` until the settings load. */
  const [ai, setAi] = useState<ChatAi | null>(null);
  const [accounts, setAccounts] = useState<AccountView[]>([]);
  const log = useRef<HTMLDivElement>(null);
  const pending = live !== null;

  useEvent<string>("chat-delta", (t) => setLive((l) => (l === null ? null : l + t)));
  useEvent("chat-restart", () => setLive((l) => (l === null ? null : "")));
  useEvent<AccountView[]>("ai-accounts", setAccounts);
  // The conversation is kept per character (spec 6.2): another character's turns are not this one's.
  useEvent("character-switched", () => setTurns([{ role: "note", text: "캐릭터가 바뀌어서 이 캐릭터와의 대화로 넘어왔어요." }]));
  useEffect(() => {
    void api.getSettings().then((s) => setAi(s.chat_ai));
    void api.aiAccounts().then(setAccounts);
  }, []);

  const choose = (next: ChatAi) => {
    setAi(next);
    setTurns((t) => [
      ...t,
      { role: "note", text: next === "auto" ? "이제부터 자동으로 골라요" : `이제부터 ${shortName(next)}가 답해요` },
    ]);
    api.setChatAi(next).catch((e) => setTurns((t) => [...t, { role: "note", text: errorText(e) }]));
  };

  useEffect(() => {
    log.current?.scrollTo({ top: log.current.scrollHeight });
  }, [turns, live]);

  /** `retryWith` asks that AI once, for a question already on screen. */
  const send = (question: string, retryWith: Provider | null = null) => {
    const q = question.trim();
    if (!q || pending) return;
    if (retryWith === null) {
      setTurns((t) => [...t, { role: "user", text: q }]);
      setDraft("");
    }
    setLive("");
    api.chatSend(q, retryWith).then(
      (r) => {
        const turn: Turn =
          r.kind === "answer"
            ? { role: "coach", text: r.text, sources: r.sources, model: r.model, provider: r.provider, note: skipNote(r.skips, r.provider) }
            : { role: "error", text: r.message, skips: r.skips, retryWith: r.retryWith, question: q };
        setTurns((t) => [...t, turn]);
        setLive(null);
      },
      (e) => {
        setTurns((t) => [...t, { role: "error", text: errorText(e), skips: [], retryWith: null, question: q }]);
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
        <div className="row">
          <div className="ai-picker" role="radiogroup" aria-label="답할 AI">
            <label className="ai-chip" title="쓸 수 있는 AI를 Claude → Codex → agy 순서로 물어요">
              <input type="radio" name="chat-ai" checked={ai === "auto"} disabled={ai === null || pending}
                onChange={() => choose("auto")} />
              <CompassIcon size={15} color="var(--accent)" />
              자동
            </label>
            {accounts.map((a) => {
              const state = accountState(a);
              return (
                <label key={a.provider} className="ai-chip" title={`${a.label}: ${accountLine(a)}`}>
                  <input type="radio" name="chat-ai" checked={ai === a.provider} disabled={ai === null || pending}
                    onChange={() => choose(a.provider)} />
                  <AiLogo provider={a.provider} size={15} muted={state !== "ok" && state !== "checking"} />
                  {shortName(a.provider)}
                  {state !== "ok" && state !== "checking" && <StatusIcon state={state} size={12} />}
                </label>
              );
            })}
          </div>
          <button type="button" onClick={clear} disabled={pending || turns.length === 0}>
            새 대화
          </button>
        </div>
      </div>
      <ChosenLine ai={ai} accounts={accounts} />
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
        {turns.map((t, i) => {
          switch (t.role) {
            case "coach":
              return (
                <div key={i} className="bubble coach">
                  <p>{t.text}</p>
                  <Sources sources={t.sources} />
                  <p className="model small muted">
                    <AiLogo provider={t.provider} size={12} />
                    모델: {t.model}
                  </p>
                  {t.note && <p className="model small muted">{t.note}</p>}
                </div>
              );
            case "error":
              return (
                <div key={i} className="bubble error">
                  <p>{t.text}</p>
                  {t.skips.length > 0 && (
                    <p className="small">{t.skips.map((s) => `${shortName(s.provider)} ${reasonText(s.reason)}`).join(" · ")}</p>
                  )}
                  {t.retryWith && (
                    <button type="button" className="retry" disabled={pending} onClick={() => send(t.question, t.retryWith)}>
                      <AiLogo provider={t.retryWith} size={14} />
                      {shortName(t.retryWith)}로 다시 묻기
                    </button>
                  )}
                </div>
              );
            case "note":
              return (
                <p key={i} className="chat-note small muted">
                  {t.text}
                </p>
              );
            case "user":
              return (
                <div key={i} className="bubble user">
                  <p>{t.text}</p>
                </div>
              );
          }
        })}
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
