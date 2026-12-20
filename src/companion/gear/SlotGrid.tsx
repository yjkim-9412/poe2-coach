import { RARITY_COLOR, SLOT_AREA, verdictTone, type GearSlot, type SlotView } from "../../shared/gear";

function SlotIcon({ slot }: { slot: SlotView }) {
  const color = slot.item ? RARITY_COLOR[slot.item.rarity] : "#6B5E45";
  return (
    <span className="gr-icon" aria-hidden="true">
      <svg width="22" height="22" viewBox="0 0 24 24" fill="none" stroke={color} strokeWidth="1.6">
        <rect x="4" y="4" width="16" height="16" rx="3" />
      </svg>
    </span>
  );
}

/** The ten slots laid out like the character screen; a card opens its side panel. */
export function SlotGrid({
  slots,
  selected,
  hideChanges,
  onPick,
}: {
  slots: SlotView[];
  selected: GearSlot | null;
  /** While a sync runs, the old "바뀜" marks are hidden. */
  hideChanges: boolean;
  onPick: (slot: GearSlot) => void;
}) {
  return (
    <div className="gr-grid">
      {slots.map((s) => (
        <button
          key={s.slot}
          type="button"
          className={`panel gr-slot ${s.slot === "weapon" || s.slot === "offhand" ? "tall" : ""}`}
          style={{ gridArea: SLOT_AREA[s.slot] }}
          aria-pressed={s.slot === selected}
          aria-label={`${s.partKo}: ${s.nameKo}, ${s.verdictKo}`}
          onClick={() => onPick(s.slot)}
        >
          <span className="gr-part">{s.partKo}</span>
          <SlotIcon slot={s} />
          <span className="gr-name" style={{ color: s.item ? RARITY_COLOR[s.item.rarity] : undefined }}>
            {s.nameKo}
          </span>
          <span className={`gr-verdict ${verdictTone(s.verdict)}`}>{s.verdictKo}</span>
          {s.changed && !hideChanges && <span className="gr-changed">● 이번 동기화에서 바뀜</span>}
        </button>
      ))}
    </div>
  );
}
