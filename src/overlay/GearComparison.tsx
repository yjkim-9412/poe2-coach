import { tx, dateLocale } from "../shared/i18n";
import type { Comparison, Equipped, ItemCard, ParsedItem } from "../shared/types";
import { swapLabel, verdictOrbText } from "../shared/format";

type Ready = Extract<Comparison, { state: "ready" }>;

function source(value: Ready) {
  const saved = new Date(value.savedAt * 1000);
  const time = saved.toDateString() === new Date().toDateString()
    ? saved.toLocaleTimeString(dateLocale(), { hour: "2-digit", minute: "2-digit", hour12: false })
    : saved.toLocaleDateString(dateLocale(), { month: "numeric", day: "numeric" });
  return tx(value.current.copied ? "overlay.comparison.sourceCopied" : "overlay.comparison.sourceSynced", { time });
}

export function ReferenceAction({ card }: { card: ItemCard }) {
  const { comparison, referenceKey, ai } = card;
  if (!comparison || !referenceKey || ai.state === "waiting") return null;
  const copied = comparison.state === "ready" && comparison.current.copied;
  const [before, after] = tx(copied ? "overlay.comparison.actionReturn" : "overlay.comparison.actionSwitch", { key: "{key}" }).split("{key}");
  return (
    <p className={"card-note reference-action" + (copied ? " copied" : "")}>
      {before}<kbd>{referenceKey}</kbd>{after}
    </p>
  );
}

export function QuickComparison({ value }: { value: Comparison }) {
  if (value.state === "deferred") {
    return (
      <div className="compare compare-note">
        <p className="card-note">{tx("overlay.comparison.deferred", { reason: value.reason })}</p>
      </div>
    );
  }
  return (
    <div className="compare">
      <p className="card-note comparison-source">
        <b>{value.slot} · {value.current.name ? `${value.current.name} (${value.current.base})` : value.current.base}</b>
        <span className={value.current.copied ? "copied" : "synced"}>{source(value)}</span>
      </p>
      {!value.lines.length && <p className="card-note">{tx("overlay.comparison.noDifferences")}</p>}
      {value.lines.slice(0, 2).map(({ kind, text }, i) => (
        <p className={"difference " + kind} key={i}><strong>{tx(`overlay.comparison.change.${kind}`)}</strong>{text}</p>
      ))}
    </div>
  );
}

function GearName({ label, item }: { label: string; item: Equipped | ParsedItem }) {
  const detail = [
    item.name && item.base, item.itemLevel != null && "iLv. " + item.itemLevel,
    item.quality ? tx("items.metaQuality", { quality: item.quality }) : null, item.corrupted && tx("items.metaCorrupted"),
  ].filter(Boolean).join(" · ");
  return (
    <div className="gear-name">
      <span>{label}</span>
      <strong>{item.name ?? item.base}</strong>
      {detail && <small>{detail}</small>}
    </div>
  );
}

/** Keep both complete rolls aligned. Never infer an upgrade from just a positive number. */
export function GearComparison({ card, value }: { card: ItemCard; value: Ready }) {
  const { ai } = card;
  const verdict = ai.state === "answered" ? ai.verdict : null;
  const swap = verdict?.swap;
  const limit = 4;
  return (
    <div className="swap">
      {verdict && (
        <div className={"swap-advice " + (swap?.choice ?? "check")}>
          <strong>{swap ? swapLabel(swap.choice) : tx("overlay.comparison.noSwapOpinion")}</strong>
          <span>{swap?.reason || tx("overlay.comparison.noSwapReason")}</span>
        </div>
      )}
      <div className="swap-meta">
        <strong>{tx("overlay.comparison.metaTitle", { slot: value.slot })}</strong>
        <span className={value.current.copied ? "copied" : "synced"}>{source(value)}</span>
      </div>
      <div className="swap-table">
        <div className="swap-row gear-pair">
          <GearName label={value.current.copied ? tx("overlay.comparison.labelCopied") : tx("overlay.comparison.labelSynced")} item={value.current} />
          <span aria-hidden="true">→</span>
          <GearName label={tx("overlay.comparison.labelCandidate")} item={card.item} />
        </div>
        {!value.lines.length && <p className="swap-rest">{tx("overlay.comparison.noDifferences")}</p>}
        {value.lines.slice(0, limit).map(({ kind, before, after }, i) => (
          <div key={i} className={"swap-row roll-pair " + kind}>
            <span>{before || "—"}</span>
            <strong>{tx(`overlay.comparison.change.${kind}`)}</strong>
            <span>{after || "—"}</span>
          </div>
        ))}
        {value.lines.length > limit && <p className="swap-rest">{tx("overlay.comparison.moreChanges", { count: value.lines.length - limit })}</p>}
      </div>
      <div className="candidate-note">
        <b>{tx("overlay.comparison.candidateEval")}</b> {verdict?.summary || card.app.lineKo}
      </div>
      {verdict && <p className="card-note">{verdictOrbText(verdict)}</p>}
      {ai.state === "waiting" && <p className="card-note">{tx("overlay.comparison.comparingAi")}</p>}
      {ai.state === "answered" && ai.reused && <p className="card-note">{tx("overlay.comparison.reusedPair")}</p>}
    </div>
  );
}
