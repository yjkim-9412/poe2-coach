import { tx } from "../../shared/i18n";
import {
  aiHeadline, aiWhy, lookForText, RARITY_COLOR, reviewFoot, roomText, verdictTone, type GearReview, type SlotView,
} from "../../shared/gear";
import { useIcons } from "../../shared/icons";
import { SlotIcon } from "./SlotGrid";

function Pips({ used, max }: { used: number; max: number }) {
  return (
    <span className="gr-pips" aria-hidden="true">
      {Array.from({ length: max }, (_, i) => (
        <i key={i} className={i < used ? "u" : undefined} />
      ))}
    </span>
  );
}

function Review({
  review,
  lookFor,
  asking,
  error,
  onAsk,
}: {
  review: GearReview;
  /** 바꿀 때 찾을 옵션: the build's wishes the item lacks, from the app. */
  lookFor: string;
  asking: boolean;
  error: string | null;
  onAsk: (again: boolean) => void;
}) {
  if (asking) {
    return (
      <>
        <p className="gr-asking">
          <span className="gr-dot busy" aria-hidden="true" />
          {tx("gear.sidePanel.asking")}
        </p>
        <p className="gr-note">{tx("gear.sidePanel.askingPrivacy")}</p>
      </>
    );
  }
  if (review.state === "none") {
    return (
      <>
        <p className="gr-soft">{tx("gear.sidePanel.noneIntro")}</p>
        {error && (
          <p className="message error" role="alert">
            {error}
          </p>
        )}
        <button type="button" className="gr-ask" onClick={() => onAsk(false)}>
          {error ? tx("gear.sidePanel.retryButton") : tx("gear.sidePanel.askButton")}
        </button>
        <p className="gr-note">{reviewFoot(review)}</p>
      </>
    );
  }
  const v = review.verdict;
  return (
    <>
      <p className={`gr-ai-head ${v.verdict === "fit" ? "good" : v.verdict === "poor" ? "bad" : "plain"}`}>
        {aiHeadline(v.verdict)}
        {review.state === "stale" && <span className="gr-badge warn">{tx("gear.sidePanel.staleBadge")}</span>}
      </p>
      <p className="gr-soft">{aiWhy(v)}</p>
      <p className="gr-look">
        {tx("gear.sidePanel.lookFor")} <span>{lookFor}</span>
      </p>
      <p className="gr-note">{reviewFoot(review)}</p>
      {review.state === "stale" && (
        <button type="button" className="gr-ask" onClick={() => onAsk(true)}>
          {tx("gear.sidePanel.askStaleAgain")}
        </button>
      )}
    </>
  );
}

/** The chosen slot: its verdict, modifiers, free room, the item worn before and its AI review. */
export function SidePanel({
  slot,
  review,
  asking,
  error,
  onAsk,
}: {
  slot: SlotView;
  review: GearReview;
  asking: boolean;
  error: string | null;
  onAsk: (again: boolean) => void;
}) {
  const color = slot.item ? RARITY_COLOR[slot.item.rarity] : undefined;
  const icons = useIcons();
  return (
    <aside className="panel gr-side" aria-label={tx("gear.sidePanel.ariaLabel")}>
      <div className="gr-side-head">
        <SlotIcon slot={slot} icons={icons} />
        <div className="gr-min">
          <p className={`gr-side-verdict ${verdictTone(slot.verdict)}`}>{slot.verdictKo}</p>
          <p className="gr-side-name" style={{ color }}>
            {slot.nameKo}
          </p>
          <p className="gr-note">
            {slot.partKo}
            {slot.metaKo && ` · ${slot.metaKo}`}
          </p>
        </div>
      </div>
      {slot.room && (
        <p className="gr-note">
          {tx("gear.sidePanel.prefix")}
          <Pips used={slot.room.prefixUsed} max={slot.room.prefixMax} />
          {roomText(slot.room.prefixUsed, slot.room.prefixMax)} · <span>{tx("gear.sidePanel.suffix")}</span>
          <Pips used={slot.room.suffixUsed} max={slot.room.suffixMax} />
          {roomText(slot.room.suffixUsed, slot.room.suffixMax)}
        </p>
      )}
      {slot.mods.length > 0 && (
        <table className="gr-table">
          <thead>
            <tr>
              <th scope="col" style={{ width: "60%" }}>
                {tx("gear.sidePanel.colMod")}
              </th>
              <th scope="col">{tx("gear.sidePanel.colSide")}</th>
              <th scope="col">{tx("gear.sidePanel.colTier")}</th>
            </tr>
          </thead>
          <tbody>
            {slot.mods.map((m, i) => (
              <tr key={i}>
                <td className={m.wanted ? "gr-wanted" : undefined}>{m.text}</td>
                <td>{m.sideKo}</td>
                <td>{m.tierKo}</td>
              </tr>
            ))}
          </tbody>
        </table>
      )}
      <p className="gr-reason">{slot.reasonKo}</p>
      {slot.previousKo && <p className="gr-prev">{tx("gear.sidePanel.previous", { text: slot.previousKo })}</p>}
      {slot.canReview && (
        <section className="gr-review" aria-label={tx("gear.sidePanel.reviewAria")}>
          <h2>{tx("gear.sidePanel.reviewHeading")}</h2>
          <Review review={review} lookFor={lookForText(slot)} asking={asking} error={error} onAsk={onAsk} />
        </section>
      )}
    </aside>
  );
}
