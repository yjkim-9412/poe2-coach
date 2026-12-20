import type { Comparison, Equipped, ItemCard, ParsedItem } from "../shared/types";
import { SWAP_LABEL, verdictOrbText } from "../shared/format";

type Ready = Extract<Comparison, { state: "ready" }>;
const CHANGE = { gained: "얻음", lost: "잃음", changed: "변화" };

function source(value: Ready) {
  const saved = new Date(value.savedAt * 1000);
  const time = saved.toDateString() === new Date().toDateString()
    ? saved.toLocaleTimeString("ko-KR", { hour: "2-digit", minute: "2-digit", hour12: false })
    : `${saved.getMonth() + 1}/${saved.getDate()}`;
  return (value.current.copied ? "복사 장비" : "내 장비") + " · " + time;
}

export function ReferenceAction({ card }: { card: ItemCard }) {
  const { comparison, referenceKey, ai } = card;
  if (!comparison || !referenceKey || ai.state === "waiting") return null;
  const copied = comparison.state === "ready" && comparison.current.copied;
  return (
    <p className={"card-note reference-action" + (copied ? " copied" : "")}>
      {copied
        ? <>이 카드만 적용 · <kbd>{referenceKey}</kbd> 내 장비로 복귀</>
        : <>다른 장비 복사 후 <kbd>{referenceKey}</kbd> 이 카드와 비교</>}
    </p>
  );
}

export function QuickComparison({ value }: { value: Comparison }) {
  if (value.state === "deferred") {
    return (
      <div className="compare compare-note">
        <p className="card-note">비교 보류 · {value.reason}</p>
      </div>
    );
  }
  return (
    <div className="compare">
      <p className="card-note comparison-source">
        <b>{value.slot} · {value.current.name ? `${value.current.name} (${value.current.base})` : value.current.base}</b>
        <span className={value.current.copied ? "copied" : "synced"}>{source(value)}</span>
      </p>
      {!value.lines.length && <p className="card-note">비교한 옵션 차이 없음</p>}
      {value.lines.slice(0, 2).map(({ kind, text }, i) => (
        <p className={"difference " + kind} key={i}><strong>{CHANGE[kind]}</strong>{text}</p>
      ))}
    </div>
  );
}

function GearName({ label, item }: { label: string; item: Equipped | ParsedItem }) {
  const detail = [
    item.name && item.base, item.itemLevel != null && "iLv. " + item.itemLevel,
    item.quality ? "퀄리티 " + item.quality + "%" : null, item.corrupted && "타락",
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
          <strong>{swap ? SWAP_LABEL[swap.choice] : "교체 의견 없음"}</strong>
          <span>{swap?.reason || "AI가 후보만 평가했어요. 아래 옵션을 직접 비교해 주세요."}</span>
        </div>
      )}
      <div className="swap-meta">
        <strong>{value.slot} · 옵션 비교</strong>
        <span className={value.current.copied ? "copied" : "synced"}>{source(value)}</span>
      </div>
      <div className="swap-table">
        <div className="swap-row gear-pair">
          <GearName label={value.current.copied ? "복사한 기준" : "동기화 기준"} item={value.current} />
          <span aria-hidden="true">→</span>
          <GearName label="교체 후보" item={card.item} />
        </div>
        {!value.lines.length && <p className="swap-rest">비교한 옵션 차이 없음</p>}
        {value.lines.slice(0, limit).map(({ kind, before, after }, i) => (
          <div key={i} className={"swap-row roll-pair " + kind}>
            <span>{before || "—"}</span>
            <strong>{CHANGE[kind]}</strong>
            <span>{after || "—"}</span>
          </div>
        ))}
        {value.lines.length > limit && <p className="swap-rest">이 외 옵션 변화 {value.lines.length - limit}개</p>}
      </div>
      <div className="candidate-note">
        <b>후보 평가</b> {verdict?.summary || card.app.lineKo}
      </div>
      {verdict && <p className="card-note">{verdictOrbText(verdict)}</p>}
      {ai.state === "waiting" && <p className="card-note">빌드 기준과 두 장비의 옵션을 비교하고 있어요.</p>}
      {ai.state === "answered" && ai.reused && <p className="card-note">같은 장비 조합의 이전 AI 답변이에요.</p>}
    </div>
  );
}
