import { tx } from "../../shared/i18n";
import type { ReactNode } from "react";
import type { SyncBar as Bar } from "../../shared/gear";

/**
 * The line at the top of 내 장비: the sync state and its one button (SyncStates canvas), and under them `children`: the
 * character's PoB file with its "이 파일이 맞나요?" (spec 6.6).
 */
export function SyncBar({
  bar,
  source,
  auto,
  onButton,
  onOpenSettings,
  children,
}: {
  bar: Bar;
  source: string | null;
  auto: string;
  onButton: () => void;
  onOpenSettings: () => void;
  children?: ReactNode;
}) {
  return (
    <section className={`panel gr-bar ${bar.tone}`} aria-label={tx("gear.syncBar.ariaLabel")}>
      <span className={bar.tone === "busy" ? "gr-dot busy" : "gr-dot"} aria-hidden="true" />
      <div className="gr-bar-text">
        <p className="gr-bar-title" aria-live="polite">
          {bar.title}
        </p>
        <p className="gr-bar-sub">{bar.sub}</p>
        {source && <p className="gr-bar-sub">{source}</p>}
      </div>
      <p className="gr-bar-auto">
        {auto} ·{" "}
        <button type="button" className="gr-link" onClick={onOpenSettings}>
          {tx("app.change")}
        </button>
      </p>
      <button type="button" className={bar.button.primary ? "primary" : undefined} disabled={bar.button.disabled} onClick={onButton}>
        {bar.button.label}
      </button>
      {children && <div className="gr-bar-pob">{children}</div>}
    </section>
  );
}
