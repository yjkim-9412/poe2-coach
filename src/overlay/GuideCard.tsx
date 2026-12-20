import type { Guide } from "../shared/types";
import { GemGuide } from "./GemGuide";
import { guideTime } from "../shared/format";
import { CompassIcon } from "../shared/CompassIcon";

export function GuideCard({ guide, folded }: { guide: Guide; folded: boolean }) {
  const { title, now, next, target, key, levelUp } = guide;
  if (!folded && guide.gems) return <GemGuide guide={guide} board={guide.gems} />;
  return (
    <section className={folded ? "card guide folded" : "card guide"} aria-label="육성 가이드">
      <div className="guide-details">
        <div className="card-head">
          <CompassIcon size={16} color="var(--accent)" />
          <span className="who">{levelUp ? "레벨업 · 지금 할 일" : "지금 할 일"}</span>
          <span className="when"><span role="timer" aria-live="off">{guideTime(guide)}</span>{key && <> · <kbd>{key}</kbd> 닫기</>}</span>
        </div>
        <p className="card-title">{title}</p>
      </div>
      <p className="guide-row now"><span>{levelUp ? "레벨업 " + guideTime(guide) : "지금 확인"}</span><strong>{now}</strong></p>
      <div className="guide-details">
        {next && <p className="guide-row"><span>다음 젬</span>{next}</p>}
        {target && <p className="guide-row"><span>패시브 목표</span>{guide.targetOrder && `#${guide.targetOrder} `}{target}</p>}
      </div>
    </section>
  );
}
