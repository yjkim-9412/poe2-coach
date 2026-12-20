import { tx } from "../shared/i18n";
import type { GemBoard, GemGoal, Guide } from "../shared/types";
import { GameArt } from "../shared/GameArt";
import { gemIcon, useIcons, type IconTable } from "../shared/icons";
import { guideTime } from "../shared/format";
import { CompassIcon } from "../shared/CompassIcon";
import "./gem-guide.css";

function Facet() {
  return (
    <svg width="16" height="19" viewBox="0 0 16 19" fill="none" aria-hidden="true">
      <path d="M8 1 15 6 13 14 8 18 3 14 1 6Z" stroke="currentColor" fill="currentColor" fillOpacity=".16" />
      <path d="M8 1 11 7 8 15 5 7Z" fill="currentColor" fillOpacity=".75" />
      <path d="M1 6 5 7 3 14M15 6 11 7 13 14M8 15V18" stroke="currentColor" strokeWidth=".8" />
      <path d="M8 1 5 7 1 6Z" fill="white" fillOpacity=".55" />
    </svg>
  );
}

type Named = Pick<GemGoal, "name" | "nameEn">;

function GemArt({ table, gem, size }: { table: IconTable | null; gem: Named; size: number }) {
  const src = gemIcon(table, gem.nameEn) ?? gemIcon(table, gem.name);
  return (
    <span className="gem-art" aria-hidden="true" style={{ width: size, height: size }}>
      <GameArt key={src} src={src} fallback={<Facet />} size={size} />
    </span>
  );
}

function UncutLevel({ gem, type }: { gem: Named & { uncutLevel: number | null }; type: string }) {
  const n = gem.uncutLevel;
  if (!n || n < 1) return null;
  return (
    <small className="uncut-level" aria-label={tx("overlay.gemGuide.uncutAria", { name: gem.name, type, level: n })}>
      {tx("overlay.gemGuide.uncutLabel", { level: n })}
    </small>
  );
}

function GemRow({ goal, selected, level, icons }: { goal: GemGoal; selected: boolean; level: number; icons: IconTable | null }) {
  const type = !goal.needSkill ? "link" : goal.spirit ? "spirit" : "skill";
  const primary = goal.needSkill ? goal : goal.supports[0] ?? goal;
  const extra = goal.needSkill ? goal.supports : goal.supports.slice(1);
  const remaining = goal.level - level;
  const kind = { link: tx("overlay.gemGuide.kind.link"), skill: tx("overlay.gemGuide.kind.skill"), spirit: tx("overlay.gemGuide.kind.spirit") }[type];
  return (
    <li className={"gem-row " + type} aria-current={selected || undefined}>
      <div className="gem-kind"><GemArt table={icons} gem={primary} size={34} />{kind}</div>
      <div className="gem-main">
        <div className="gem-title">
          <strong>{primary.name}</strong>
          <UncutLevel gem={primary} type={kind} />
        </div>
        {extra.length > 0 && (
          <span className="gem-links">
            {goal.needSkill && <b>{tx("overlay.gemGuide.supportsLabel")}</b>}
            {extra.map((s, i) => (
              <span key={s.nameEn + i}>
                <GemArt table={icons} gem={s} size={20} />{s.name}<UncutLevel gem={s} type={tx("overlay.gemGuide.kind.link")} />
              </span>
            ))}
          </span>
        )}
        {!goal.needSkill && <span className="gem-parent">↳ <GemArt table={icons} gem={goal} size={18} />{tx("overlay.gemGuide.linkToParent", { name: goal.name })}</span>}
        {selected && goal.hint && <span>{goal.hint}</span>}
      </div>
      <div className="gem-due">
        <small>{tx("overlay.gemGuide.charLabel")}</small>
        <span>{tx("overlay.alert.levelUpHead", { level: goal.level })}</span>
        {remaining > 0 ? <b>{tx("overlay.gemGuide.remainingLevels", { count: remaining })}</b> : remaining === 0 && <b>{tx("overlay.gemGuide.dueNow")}</b>}
      </div>
    </li>
  );
}

const PAGE_SIZE = 2;
function Group({ board, soon, cursor, icons }: { board: GemBoard; soon: boolean; cursor: number; icons: IconTable | null }) {
  const goals = soon ? board.soon : board.now;
  const title = soon ? tx("overlay.gemGuide.sectionSoon") : tx("overlay.gemGuide.sectionNow");
  const index = cursor - (soon ? board.now.length : 0);
  const start = index < 0 || index >= goals.length ? 0 : Math.floor(index / PAGE_SIZE) * PAGE_SIZE;
  const items = goals.slice(start, start + PAGE_SIZE);
  return (
    <div className={soon ? "gem-section soon" : "gem-section now"}>
      <div className="gem-heading">
        <strong>{title}</strong>
        <span>{tx(goals.length > PAGE_SIZE ? "overlay.gemGuide.groupRange" : "overlay.gemGuide.groupCount", { start: start + 1, end: start + items.length, count: goals.length })}</span>
      </div>
      {items.length > 0 ? (
        <ul aria-label={title}>
          {items.map((goal, i) => (
            <GemRow key={goal.name + goal.level + i} goal={goal} icons={icons} level={board.level} selected={index === start + i} />
          ))}
        </ul>
      ) : (
        <p className="gem-empty">
          {!soon ? tx("overlay.gemGuide.nowEmpty") : board.later ? (
            <>{tx("overlay.gemGuide.soonEmptyLater", { level: board.later.level })}<br />{board.later.needSkill
              ? <>{board.later.name} <UncutLevel gem={board.later} type={board.later.spirit ? tx("overlay.gemGuide.kind.spirit") : tx("overlay.gemGuide.kind.skill")} /></>
              : <>{tx("overlay.gemGuide.laterSupports", { name: board.later.name })} {board.later.supports.map(s => (
                  <span key={s.nameEn}> {s.name} <UncutLevel gem={s} type={tx("overlay.gemGuide.kind.link")} /></span>
                ))}</>}</>
          ) : tx("overlay.gemGuide.soonEmptyNone")}
        </p>
      )}
    </div>
  );
}

export function GemGuide({ guide, board }: { guide: Guide; board: GemBoard }) {
  const icons = useIcons();
  const { title, target, targetOrder, key, nextKey, doneKey, undo, warning } = guide;
  const selected = guide.selected ?? 0;
  const count = board.now.length + board.soon.length;
  const canMark = selected < board.now.length;
  return (
    <section className="card gem-guide" aria-label={tx("overlay.gemGuide.ariaLabel")}>
      <div className="card-head">
        <CompassIcon size={16} color="var(--accent)" />
        <span className="who">{guide.levelUp ? tx("overlay.gemGuide.whoLevelUp") : tx("overlay.gemGuide.whoManual")}</span>
        <span className="when"><span role="timer" aria-live="off">{guideTime(guide)}</span>{key && <> · <kbd>{key}</kbd> {tx("overlay.guide.closeHint")}</>}</span>
      </div>
      <p className="card-title">{title}</p>
      {guide.gemSync?.at && (
        <p className="gem-sync-line">
          {guide.gemSync.warning ? tx("overlay.gemGuide.syncPrevious") : tx("overlay.gemGuide.syncConfirmed")}
          {guide.gemSync.level ? " · " + tx("overlay.alert.levelUpHead", { level: guide.gemSync.level }) : ""}
          {" · " + tx("overlay.gemGuide.syncSummary", { skills: guide.gemSync.skills, links: guide.gemSync.links })}
        </p>
      )}
      <Group board={board} icons={icons} cursor={selected} soon={false} />
      <Group board={board} icons={icons} cursor={selected} soon />
      {target && <p className="gem-passive"><span>{tx("overlay.gemGuide.passiveTarget")}</span><strong>{targetOrder && "#" + targetOrder + " "}{target}</strong></p>}
      {warning && <p className="gem-warning" role="status">{warning}</p>}
      {undo && <p className="gem-success" role="status">{tx("overlay.gemGuide.undoDone", { name: undo })}</p>}
      {(count > 0 || undo) && (
        <div className="gem-keys">
          {nextKey && (count > 1 || undo) && <span><kbd>{nextKey}</kbd> {undo ? tx("overlay.gemGuide.keyContinue") : tx("overlay.gemGuide.keyNext")}</span>}
          {doneKey && (canMark || undo) && <span><kbd>{doneKey}</kbd> {undo ? tx("overlay.gemGuide.keyUndo") : tx("overlay.gemGuide.keyMarkDone")}</span>}
          {!canMark && !undo && <span>{tx("overlay.gemGuide.previewOnly")}</span>}
        </div>
      )}
    </section>
  );
}
