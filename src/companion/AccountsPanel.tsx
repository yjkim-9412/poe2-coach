import { useEffect, useState } from "react";
import { api, errorText } from "../shared/api";
import { windowText } from "../shared/format";
import { useEvent } from "../shared/useEvent";
import type { AccountView, Provider, SignIn } from "../shared/types";

const SIGN_IN: Record<SignIn, string> = {
  yes: "로그인됨",
  no: "로그인 필요",
  unknown: "확인 못 함",
  notInstalled: "설치 안 됨",
};

/**
 * "AI 계정" on the settings tab (spec 2026-12-20 5.7): each AI's sign-in, plan and limits, read with the AI's own
 * commands. Signing in happens in the AI's own window; the app never sees it.
 */
export function AccountsPanel() {
  const [accounts, setAccounts] = useState<AccountView[]>([]);
  /** The AI whose sign-in window is open, and when it was opened (unix seconds). */
  const [signingIn, setSigningIn] = useState<{ provider: Provider; since: number } | null>(null);
  const [problem, setProblem] = useState<string | null>(null);

  const show = (views: AccountView[]) => {
    setAccounts(views);
    // The window closed and the AI was checked again.
    setSigningIn((s) =>
      s && views.some((v) => v.provider === s.provider && !v.checking && (v.status?.checkedAt ?? 0) >= s.since) ? null : s,
    );
  };
  useEffect(() => void api.aiAccounts().then(show, (e) => setProblem(errorText(e))), []);
  useEvent<AccountView[]>("ai-accounts", show);

  const refresh = () => {
    setProblem(null);
    api.aiAccounts(true).then(show, (e) => setProblem(errorText(e)));
  };
  const logIn = (provider: Provider) => {
    setProblem(null);
    setSigningIn({ provider, since: Math.floor(Date.now() / 1000) });
    api.aiLogin(provider).catch((e) => {
      setSigningIn(null);
      setProblem(errorText(e));
    });
  };
  const checking = accounts.some((a) => a.checking);

  return (
    <div className="accounts">
      <div className="row">
        <button type="button" onClick={refresh} disabled={checking}>
          새로고침
        </button>
        {checking && <span className="small muted">확인 중…</span>}
      </div>
      <ul className="accounts-list" role="status">
        {accounts.map((a) => {
          const s = a.status;
          const canLogIn = s !== null && (s.signIn === "no" || s.signIn === "unknown");
          return (
            <li key={a.provider}>
              <div className="account-head">
                <strong>{a.label}</strong>
                <span className={s?.signIn === "yes" ? "ok" : "muted"}>
                  {s?.signIn === "yes" ? "●" : "○"} {s ? SIGN_IN[s.signIn] : a.checking ? "확인 중" : "확인 못 함"}
                  {s?.plan ? ` · ${s.plan}` : ""}
                </span>
                {canLogIn && (
                  <button type="button" onClick={() => logIn(a.provider)} disabled={signingIn !== null}>
                    로그인
                  </button>
                )}
              </div>
              {s?.windows.map((w) => (
                <div key={w.label} className="usage">
                  <span className="bar" aria-hidden="true">
                    <span style={{ width: `${Math.min(100, Math.max(0, w.usedPercent))}%` }} />
                  </span>
                  <span className="small">{windowText(w)}</span>
                </div>
              ))}
            </li>
          );
        })}
      </ul>
      {signingIn && <p className="message ok">로그인 창에서 진행해 주세요. 창을 닫으면 다시 확인해요.</p>}
      {problem && <p className="message error">{problem}</p>}
      <p className="small muted" style={{ margin: "4px 0 0" }}>
        묻는 순서: 자동일 때 Claude → Codex → agy (쓸 수 없는 AI는 건너뛰어요)
      </p>
      <p className="small muted" style={{ margin: "2px 0 0" }}>앱은 API 키나 로그인 정보를 저장하지 않아요.</p>
    </div>
  );
}
