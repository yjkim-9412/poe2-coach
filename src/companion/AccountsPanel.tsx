import { tx } from "../shared/i18n";
import { useEffect, useState } from "react";
import { AiLogo } from "../shared/AiLogo";
import { api, errorText } from "../shared/api";
import { accountState, signInText, usageLevel, windowText, type AccountState } from "../shared/format";
import { StatusIcon } from "../shared/StatusIcon";
import { useEvent } from "../shared/useEvent";
import type { AccountView, Provider } from "../shared/types";

/** What the line beside the status icon says. */
function stateText(a: AccountView, state: AccountState): string {
  if (state === "usedUp") return tx("accounts.usedUp");
  return signInText(a);
}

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
          {tx("accounts.refresh")}
        </button>
        {checking && <span className="small muted">{tx("accounts.checkingEllipsis")}</span>}
      </div>
      <ul className="accounts-list" role="status">
        {accounts.map((a) => {
          const s = a.status;
          const state = accountState(a);
          // While a check runs, the logo keeps the last known look instead of blinking grey.
          const usable = accountState({ ...a, checking: false }) === "ok";
          const canLogIn = s !== null && (s.signIn === "no" || s.signIn === "unknown");
          return (
            <li key={a.provider} className="account">
              <span className="ai-tile">
                <AiLogo provider={a.provider} size={20} muted={!usable} />
              </span>
              <div className="account-body">
                <div className="account-head">
                  <strong>{a.label}</strong>
                  {s?.plan && <span className="plan">{s.plan}</span>}
                  {canLogIn && (
                    <button type="button" onClick={() => logIn(a.provider)} disabled={signingIn}>
                      {tx("accounts.signIn")}
                    </button>
                  )}
                </div>
                <p className="account-state">
                  <StatusIcon state={state} />
                  {state === "checking" ? tx("accounts.checking") : stateText(a, state)}
                </p>
                {s?.windows.map((w) => (
                  <div key={w.label} className="usage">
                    <span className={`bar ${usageLevel(w.usedPercent)}`} aria-hidden="true">
                      <span style={{ width: `${Math.min(100, Math.max(0, w.usedPercent))}%` }} />
                    </span>
                    <span className="small">{windowText(w)}</span>
                  </div>
                ))}
              </div>
            </li>
          );
        })}
      </ul>
      {signingIn && <p className="message ok">{tx("accounts.signingInNotice")}</p>}
      {problem && <p className="message error">{problem}</p>}
      <p className="small muted accounts-note">{tx("accounts.autoOrderNote")}</p>
      <p className="small muted accounts-note">{tx("accounts.privacyNote")}</p>
    </div>
  );
}
