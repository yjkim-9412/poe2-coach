import { tx } from "../../shared/i18n";
import { GameArt } from "../../shared/GameArt";
import { RARITY_COLOR, SLOT_AREA, verdictTone, type GearSlot, type SlotView } from "../../shared/gear";
import { itemIcon, useIcons, type IconTable } from "../../shared/icons";

/** The item's picture; a rarity-coloured square without one. */
export function SlotIcon({ slot, icons }: { slot: SlotView; icons: IconTable | null }) {
  const color = slot.item ? RARITY_COLOR[slot.item.rarity] : "#6B5E45";
  const square = (
    <svg width="22" height="22" viewBox="0 0 24 24" fill="none" stroke={color} strokeWidth="1.6">
      <rect x="4" y="4" width="16" height="16" rx="3" />
    </svg>
  );
  return (
    <span className="gr-icon" aria-hidden="true">
      <GameArt src={slot.item ? itemIcon(icons, slot.item) : null} fallback={square} />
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
  const icons = useIcons();
  return (
    <div className="gr-grid">
      {slots.map((s) => (
        <button
          key={s.slot}
          type="button"
          className={`panel gr-slot ${s.slot === "weapon" || s.slot === "offhand" ? "tall" : ""}`}
          style={{ gridArea: SLOT_AREA[s.slot] }}
          aria-pressed={s.slot === selected}
          aria-label={tx("gear.slotGrid.slotAria", { part: s.partKo, name: s.nameKo, verdict: s.verdictKo })}
          onClick={() => onPick(s.slot)}
        >
          <span className="gr-part">{s.partKo}</span>
          <SlotIcon slot={s} icons={icons} />
          <span className="gr-name" style={{ color: s.item ? RARITY_COLOR[s.item.rarity] : undefined }}>
            {s.nameKo}
          </span>
          <span className={`gr-verdict ${verdictTone(s.verdict)}`}>{s.verdictKo}</span>
          {s.changed && !hideChanges && <span className="gr-changed">{tx("gear.slotGrid.changedBadge")}</span>}
        </button>
      ))}
    </div>
  );
}
