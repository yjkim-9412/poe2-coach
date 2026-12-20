import type { SyncBar as Bar } from "../../shared/gear";

/** The line at the top of 내 장비: the sync state and its one button (SyncStates canvas). */
export function SyncBar({
  bar,
  source,
  auto,
  onButton,
  onOpenSettings,
}: {
  bar: Bar;
  source: string | null;
  auto: string;
  onButton: () => void;
  onOpenSettings: () => void;
}) {
  return (
    <section className={`panel gr-bar ${bar.tone}`} aria-label="장비 동기화">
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
          바꾸기
        </button>
      </p>
      <button type="button" className={bar.button.primary ? "primary" : undefined} disabled={bar.button.disabled} onClick={onButton}>
        {bar.button.label}
      </button>
    </section>
  );
}
