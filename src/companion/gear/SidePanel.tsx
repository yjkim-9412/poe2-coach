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
          AI가 이 장비를 보는 중이에요…
        </p>
        <p className="gr-note">보내는 것: 아이템 옵션, 빌드가 원하는 옵션, 지금 저항 값. 캐릭터 이름은 보내지 않아요.</p>
      </>
    );
  }
  if (review.state === "none") {
    return (
      <>
        <p className="gr-soft">위 판단은 앱이 바로 낸 거예요. 왜 그런지, 무엇으로 바꿀지 AI에게 자세히 물어볼 수 있어요.</p>
        {error && (
          <p className="message error" role="alert">
            {error}
          </p>
        )}
        <button type="button" className="gr-ask" onClick={() => onAsk(false)}>
          {error ? "다시 묻기" : "이 장비 AI 리뷰 받기"}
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
        {review.state === "stale" && <span className="gr-badge warn">예전 기준</span>}
      </p>
      <p className="gr-soft">{aiWhy(v)}</p>
      <p className="gr-look">
        바꿀 때 찾을 옵션: <span>{lookFor}</span>
      </p>
      <p className="gr-note">{reviewFoot(review)}</p>
      {review.state === "stale" && (
        <button type="button" className="gr-ask" onClick={() => onAsk(true)}>
          빌드가 바뀌었으면 다시 묻기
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
    <aside className="panel gr-side" aria-label="고른 장비와 개별 리뷰">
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
          접두
          <Pips used={slot.room.prefixUsed} max={slot.room.prefixMax} />
          {roomText(slot.room.prefixUsed, slot.room.prefixMax)} · 접미
          <Pips used={slot.room.suffixUsed} max={slot.room.suffixMax} />
          {roomText(slot.room.suffixUsed, slot.room.suffixMax)}
        </p>
      )}
      {slot.mods.length > 0 && (
        <table className="gr-table">
          <thead>
            <tr>
              <th scope="col" style={{ width: "60%" }}>
                옵션
              </th>
              <th scope="col">자리</th>
              <th scope="col">등급</th>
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
      {slot.previousKo && <p className="gr-prev">동기화 전에 끼던 것 — {slot.previousKo}</p>}
      {slot.canReview && (
        <section className="gr-review" aria-label="AI 개별 리뷰">
          <h2>AI 개별 리뷰</h2>
          <Review review={review} lookFor={lookForText(slot)} asking={asking} error={error} onAsk={onAsk} />
        </section>
      )}
    </aside>
  );
}
