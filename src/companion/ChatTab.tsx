import { tx, examples } from "../shared/i18n";
import { useEffect, useRef, useState, type FormEvent, type KeyboardEvent } from "react";
import { api, errorText } from "../shared/api";
import { AiLogo } from "../shared/AiLogo";
import { CompassIcon } from "../shared/CompassIcon";
import { accountLine, accountState, reasonText, shortName, skipNote } from "../shared/format";
import { StatusIcon } from "../shared/StatusIcon";
import { useEvent } from "../shared/useEvent";
import type { AccountView, ChatAi, ChatExchange, ChatIndex, ChatView, Provider, Skip, Source } from "../shared/types";
import { ChatSessions } from "./ChatSessions";

type Turn =
  | { role: "user"; text: string }
  | { role: "coach"; text: string; sources: Source[]; model: string; provider: Provider; skips: Skip[] }
  | { role: "error"; text: string; skips: Skip[]; retryWith: Provider | null; question: string }
  | { role: "providerSwitch"; ai: ChatAi }
  | { role: "note"; text: string }
  | { role: "characterSwitch" };

function restoredTurns(exchanges: ChatExchange[]): Turn[] {
  return exchanges.flatMap<Turn>(({ question, ...answer }) => [
    { role: "user", text: question },
    { role: "coach", ...answer, skips: [] },
  ]);
}

function Sources({ sources }: { sources: Source[] }) {
  const [problem, setProblem] = useState<string | null>(null);
  if (sources.length === 0) return null;
  return (
    <div className="sources">
      <span>{tx("chat.sources")}</span>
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
  if (ai === "auto") return <p className="chat-ai-line small muted">{tx("chat.autoLine")}</p>;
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
export function ChatTab({ active }: { active: boolean }) {
  const [turns, setTurns] = useState<Turn[]>([]);
  const [index, setIndex] = useState<ChatIndex | null>(null);
  const [changing, setChanging] = useState(false);
  const [confirming, setConfirming] = useState(false);
  const [problem, setProblem] = useState<string | null>(null);
  const [reload, setReload] = useState(0);
  /** The answer as it streams; null when none is on its way. */
  const [live, setLive] = useState<string | null>(null);
  const [draft, setDraft] = useState("");
  // Unsent text belongs to the current chat and stays only in this window.
  const drafts = useRef(new Map<number | null, string>());
  /** `null` until the settings load. */
  const [ai, setAi] = useState<ChatAi | null>(null);
  const [accounts, setAccounts] = useState<AccountView[]>([]);
  const log = useRef<HTMLDivElement>(null);
  const pending = live !== null;
  const busy = pending || changing || index === null;
  const locked = busy || confirming;

  useEvent<string>("chat-delta", (t) => setLive((l) => (l === null ? null : l + t)));
  useEvent("chat-restart", () => setLive((l) => (l === null ? null : "")));
  useEvent<AccountView[]>("ai-accounts", setAccounts);
  // The conversations are kept per character (spec 6.2): after a switch the new character's are read, with a note.
  const switched = useRef(false);
  useEvent("character-switched", () => {
    switched.current = true;
    drafts.current.clear();
    setReload((n) => n + 1);
  });
  useEffect(() => {
    void api.getSettings().then((s) => setAi(s.chat_ai));
    void api.aiAccounts().then(setAccounts);
  }, []);

  useEffect(() => {
    let cancelled = false;
    setProblem(null);
    api.chatHistory().then((view) => {
      if (cancelled) return;
      setIndex(view.index);
      const restored = restoredTurns(view.exchanges);
      if (switched.current) {
        switched.current = false;
        restored.push({ role: "characterSwitch" });
      }
      setTurns(restored);
    }, (e) => { if (!cancelled) setProblem(errorText(e)); });
    return () => { cancelled = true; };
  }, [reload]);

  const changeSession = async (request: () => Promise<ChatView>, deleting = false) => {
    if (!index || busy) return;
    setChanging(true);
    setProblem(null);
    try {
      const view = await request();
      if (draft && !deleting) drafts.current.set(index.active, draft);
      setDraft(drafts.current.get(view.index.active) ?? "");
      drafts.current.delete(view.index.active);
      setIndex(view.index);
      setTurns(restoredTurns(view.exchanges));
    } catch (e) {
      setProblem(errorText(e));
    } finally {
      setChanging(false);
      setConfirming(false);
    }
  };

  const choose = (next: ChatAi) => {
    setAi(next);
    setTurns((t) => [...t, { role: "providerSwitch", ai: next }]);
    api.setChatAi(next).catch((e) => setTurns((t) => [...t, { role: "note", text: errorText(e) }]));
  };

  useEffect(() => {
    if (active) log.current?.scrollTo({ top: log.current.scrollHeight });
  }, [active, turns, live]);

  /** `retryWith` asks that AI once, for a question already on screen. */
  const send = (question: string, retryWith: Provider | null = null) => {
    const q = question.trim();
    if (!q || locked) return;
    setProblem(null);
    if (retryWith === null) {
      setTurns((t) => [...t, { role: "user", text: q }]);
      setDraft("");
    }
    setLive("");
    api.chatSend(q, retryWith).then(
      (r) => {
        if (r.kind === "answer") setIndex(r.index);
        const turn: Turn =
          r.kind === "answer"
            ? { role: "coach", text: r.text, sources: r.sources, model: r.model, provider: r.provider, skips: r.skips }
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

  return (
    <section className="section chat">
      <div className="chat-head">
        <h2>{tx("chat.heading")}</h2>
        <div className="row">
          <div className="ai-picker" role="radiogroup" aria-label={tx("chat.aiPickerAria")}>
            <label className="ai-chip" title={tx("chat.autoTooltip")}>
              <input type="radio" name="chat-ai" checked={ai === "auto"} disabled={ai === null || locked}
                onChange={() => choose("auto")} />
              <CompassIcon size={15} color="var(--accent)" />
              {tx("chat.auto")}
            </label>
            {accounts.map((a) => {
              const state = accountState(a);
              return (
                <label key={a.provider} className="ai-chip" title={`${a.label}: ${accountLine(a)}`}>
                  <input type="radio" name="chat-ai" checked={ai === a.provider} disabled={ai === null || locked}
                    onChange={() => choose(a.provider)} />
                  <AiLogo provider={a.provider} size={15} muted={state !== "ok" && state !== "checking"} />
                  {shortName(a.provider)}
                  {state !== "ok" && state !== "checking" && <StatusIcon state={state} size={12} />}
                </label>
              );
            })}
          </div>
        </div>
      </div>
      <ChosenLine ai={ai} accounts={accounts} />
      {index && (
        <ChatSessions index={index} busy={busy} hasTurns={turns.length > 0} confirming={confirming}
          onConfirm={setConfirming} onSelect={(id) => changeSession(() => api.chatSelect(id))}
          onDelete={(id) => changeSession(() => api.chatDelete(id), true)} />
      )}
      {problem && (
        <div role="alert" className="message error">
          {problem}
          {!index && <button type="button" onClick={() => setReload((n) => n + 1)}>{tx("chat.reload")}</button>}
        </div>
      )}
      <p className="muted small">
        {index && !index.warning && tx("chat.autoSavePrefix")}
        {tx("chat.contextNote")}
      </p>
      <div key={index?.active ?? "new"} className="chat-log" ref={log} aria-live="polite">
        {!index && !problem && <p className="muted">{tx("chat.loadingHistory")}</p>}
        {index && turns.length === 0 && !pending && (
          <div className="examples">
            {examples().map((e) => (
              <button key={e} type="button" disabled={locked} onClick={() => send(e)}>
                {e}
              </button>
            ))}
          </div>
        )}
        {turns.map((t, i) => {
          switch (t.role) {
            case "coach": {
              const note = skipNote(t.skips, t.provider);
              return (
                <div key={i} className="bubble coach">
                  <p>{t.text}</p>
                  <Sources sources={t.sources} />
                  <p className="model small muted">
                    <AiLogo provider={t.provider} size={12} />
                    {tx("chat.modelLabel", { model: t.model })}
                  </p>
                  {note && <p className="model small muted">{note}</p>}
                </div>
              );
            }
            case "error":
              return (
                <div key={i} className="bubble error">
                  <p>{t.text}</p>
                  {t.skips.length > 0 && (
                    <p className="small">{t.skips.map((s) => `${shortName(s.provider)} ${reasonText(s.reason)}`).join(" · ")}</p>
                  )}
                  {t.retryWith && (
                    <button type="button" className="retry" disabled={locked} onClick={() => send(t.question, t.retryWith)}>
                      <AiLogo provider={t.retryWith} size={14} />
                      {tx("chat.retryWith", { provider: shortName(t.retryWith) })}
                    </button>
                  )}
                </div>
              );
            case "providerSwitch":
              return (
                <p key={i} className="chat-note small muted">
                  {t.ai === "auto" ? tx("chat.switchedAuto") : tx("chat.switchedProvider", { provider: shortName(t.ai) })}
                </p>
              );
            case "characterSwitch":
            case "note":
              return (
                <p key={i} className="chat-note small muted">
                  {t.role === "characterSwitch" ? tx("chat.characterSwitchedNote") : t.text}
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
            <p className={live ? undefined : "muted"}>{live || tx("chat.thinking")}</p>
          </div>
        )}
      </div>
      <form className="chat-input" onSubmit={submit}>
        <label htmlFor="question" className="visually-hidden">
          {tx("chat.inputLabel")}
        </label>
        <textarea id="question" rows={2} disabled={changing || confirming || !index} value={draft} placeholder={tx("chat.inputPlaceholder")}
          onChange={(e) => setDraft(e.target.value)} onKeyDown={onKey} />
        <button type="submit" className="primary" disabled={locked || !draft.trim()}>
          {tx("chat.send")}
        </button>
      </form>
    </section>
  );
}
