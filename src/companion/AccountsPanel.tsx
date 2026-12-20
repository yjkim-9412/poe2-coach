import { useEffect, useState } from "react";
import { api, errorText } from "../shared/api";
import { signInText, windowText } from "../shared/format";
import { useEvent } from "../shared/useEvent";
import type { AccountView, Provider } from "../shared/types";

/**
 * "AI 계정" on the settings tab (spec 2026-12-20 5.7): each AI's sign-in, plan and limits, read with the AI's own
 * commands. Signing in happens in the AI's own window; the app never sees it.
 */
export function AccountsPanel() {
  const [accounts, setAccounts] = useState<AccountView[]>([]);
  const [problem, setProblem] = useState<string | null>(null);

  useEffect(() => void api.aiAccounts().then(setAccounts, (e) => setProblem(errorText(e))), []);
  useEvent<AccountView[]>("ai-accounts", setAccounts);

  const refresh = () => {
    setProblem(null);
    api.aiAccounts(true).then(setAccounts, (e) => setProblem(errorText(e)));
  };
  const logIn = (provider: Provider) => {
    setProblem(null);
    api.aiLogin(provider).catch((e) => setProblem(errorText(e)));
  };
  const checking = accounts.some((a) => a.checking);
  const signingIn = accounts.some((a) => a.signingIn);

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
                  {s?.signIn === "yes" ? "●" : "○"} {signInText(a)}
                  {s?.plan ? ` · ${s.plan}` : ""}
                </span>
                {canLogIn && (
                  <button type="button" onClick={() => logIn(a.provider)} disabled={signingIn}>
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
      <p className="small muted accounts-note">묻는 순서: 자동일 때 Claude → Codex → agy (쓸 수 없는 AI는 건너뛰어요)</p>
      <p className="small muted accounts-note">앱은 API 키나 로그인 정보를 저장하지 않아요.</p>
    </div>
  );
}
