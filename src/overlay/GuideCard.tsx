import { tx } from "../shared/i18n";
import type { Guide } from "../shared/types";
import { GemGuide } from "./GemGuide";
import { guideTime } from "../shared/format";
import { CompassIcon } from "../shared/CompassIcon";

export function GuideCard({ guide, folded }: { guide: Guide; folded: boolean }) {
  const { title, now, next, target, key, levelUp } = guide;
  if (!folded && guide.gems) return <GemGuide guide={guide} board={guide.gems} />;
  return (
    <section className={folded ? "card guide folded" : "card guide"} aria-label={tx("overlay.guide.ariaLabel")}>
      <div className="guide-details">
        <div className="card-head">
          <CompassIcon size={16} color="var(--accent)" />
          <span className="who">{levelUp ? tx("overlay.guide.whoLevelUp") : tx("overlay.guide.whoManual")}</span>
          <span className="when"><span role="timer" aria-live="off">{guideTime(guide)}</span>{key && <> · <kbd>{key}</kbd> {tx("overlay.guide.closeHint")}</>}</span>
        </div>
        <p className="card-title">{title}</p>
      </div>
      <p className="guide-row now"><span>{levelUp ? tx("overlay.guide.rowNowLevelUp", { time: guideTime(guide) }) : tx("overlay.guide.rowNow")}</span><strong>{now}</strong></p>
      <div className="guide-details">
        {next && <p className="guide-row"><span>{tx("overlay.guide.rowNextGem")}</span>{next}</p>}
        {target && <p className="guide-row"><span>{tx("overlay.guide.rowPassiveTarget")}</span>{guide.targetOrder && `#${guide.targetOrder} `}{target}</p>}
      </div>
    </section>
  );
}
