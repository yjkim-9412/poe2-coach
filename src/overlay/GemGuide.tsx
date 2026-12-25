import { tx } from "../shared/i18n";
import type { GemBoard, GemGoal, Guide } from "../shared/types";
import { GemPicture, supportWarning, uncutText } from "../shared/GemPicture";
import { useIcons, type IconTable } from "../shared/icons";
import { guideTime } from "../shared/format";
import "./gem-guide.css";

const NEXT_SHOWN = 3;
const SOON_SHOWN = 4;

/** The gem a goal is about: the support, or the skill itself. */
const gemOf = (goal: GemGoal) => (goal.needSkill ? goal : goal.supports[0] ?? goal);
const kindOf = (goal: GemGoal) => (!goal.needSkill ? "link" : goal.spirit ? "spirit" : "skill");

function Arrow() {
  return (
    <svg className="gem-arrow" width="16" height="12" viewBox="0 0 16 12" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
      <path d="M1 6h13M9.5 1.5 14 6l-4.5 4.5" />
    </svg>
  );
}

/** The one gem to deal with now, large, as it looks in the cutting window. */
function Hero({ goal, icons }: { goal: GemGoal; icons: IconTable | null }) {
  const gem = gemOf(goal);
  const warning = goal.needSkill ? null : supportWarning(gem, goal.hole, goal.replaces);
  return (
    <>
      <div className="gem-hero">
        {goal.replaces && (
          <>
            <span className="gem-old"><GemPicture table={icons} gem={goal.replaces} support size={48} /></span>
            <Arrow />
          </>
        )}
        <GemPicture table={icons} gem={gem} support={!goal.needSkill} size={goal.replaces ? 72 : 84} ring="now" />
        <div className="gem-hero-text">
          <strong>{gem.name}</strong>
          <span>{goal.needSkill ? tx("gems.intoEmpty") : tx("gems.intoSkill", { name: goal.name })}</span>
          {goal.replaces && <span>{tx("gems.swapOut", { old: goal.replaces.name })}</span>}
          <span className="gem-uncut">{uncutText(icons, gem, kindOf(goal))}</span>
        </div>
      </div>
      {goal.sockets.length > 0 && (
        <div className={"gem-sockets" + (goal.sockets.length > 3 ? " many" : "")}>
          <div className="gem-socket skill">
            <GemPicture table={icons} gem={goal} support={false} size={42} ring={goal.needSkill ? "now" : ""} />
            <strong>{goal.name}</strong>
          </div>
          {goal.sockets.map((socket, i) => {
            const here = goal.hole === i + 1;
            return (
              <div key={i} className={"gem-socket" + (here ? " here" : socket.done ? " done" : " open")} aria-current={here || undefined}>
                <GemPicture table={icons} gem={socket} support size={goal.sockets.length > 3 ? 36 : 42} ring={here ? "now" : ""} />
                <span className="gem-socket-name">{socket.name}</span>
                {(here || socket.done) && <b>{here ? tx("overlay.gemGuide.here") : tx("gems.equipped")}</b>}
              </div>
            );
          })}
        </div>
      )}
      {warning && <p className="gem-note">{warning}</p>}
      {goal.needSkill && goal.hint && <p className="gem-note">{goal.hint}</p>}
    </>
  );
}

function Row({ goal, label, icons, level }: { goal: GemGoal; label: string; icons: IconTable | null; level: string }) {
  const gem = gemOf(goal);
  return (
    <li className={goal.needSkill ? "gem-line own" : "gem-line"}>
      <b>{label}</b>
      <GemPicture table={icons} gem={gem} support={!goal.needSkill} size={30} />
      <span>{gem.name} {level && <small>{level}</small>}</span>
      {!goal.needSkill && <><Arrow /><GemPicture table={icons} gem={goal} support={false} size={26} /></>}
    </li>
  );
}

export function GemGuide({ guide, board }: { guide: Guide; board: GemBoard }) {
  const icons = useIcons();
  const { target, targetOrder, key, nextKey, doneKey, undo, warning } = guide;
  const { now, soon, later } = board;
  const selected = Math.min(guide.selected ?? 0, Math.max(0, now.length - 1));
  const goal = now[selected];
  // From the shown gem on, then round to the ones skipped before it.
  const rest = now.map((_, i) => (selected + i) % now.length).slice(1);
  const due = soon[0]?.level;
  const dueCount = soon.filter((g) => g.level === due).length;
  const ahead = !goal && soon.length > 0;
  const head = goal
    ? tx(goal.replaces ? "overlay.gemGuide.swapHead" : "overlay.gemGuide.addHead", { n: selected + 1, total: now.length })
    : ahead ? tx("overlay.gemGuide.soonHead", { level: due }) : tx("overlay.gemGuide.doneHead");
  return (
    <section className={"card gem-guide" + (ahead ? " ahead" : "")} aria-label={tx("overlay.gemGuide.ariaLabel")}>
      <div className="gem-head">
        <strong>{guide.levelUp && tx("overlay.gemGuide.levelUp") + " · "}{head}</strong>
        {ahead && <span>{tx("overlay.gemGuide.soonLeft", { count: due - board.level })}</span>}
        <span className="when" role="timer" aria-live="off">{guideTime(guide)}</span>
      </div>
      {undo && <p className="gem-success" role="status">{tx("overlay.gemGuide.marked", { name: undo })}</p>}
      {goal && <Hero goal={goal} icons={icons} />}
      {rest.length > 0 && (
        <div className="gem-list">
          <div className="gem-list-head">
            <span>{tx("overlay.gemGuide.nextOrder")}</span>
            {rest.length > NEXT_SHOWN && <span>{tx("overlay.gemGuide.more", { count: rest.length - NEXT_SHOWN })}</span>}
          </div>
          <ul>
            {rest.slice(0, NEXT_SHOWN).map((i) => {
              const n = gemOf(now[i]).uncutLevel;
              return <Row key={i} goal={now[i]} label={String(i + 1)} icons={icons} level={n ? tx("gems.level", { level: n }) : ""} />;
            })}
          </ul>
        </div>
      )}
      {goal && soon.length > 0 && <p className="gem-meta">{tx("overlay.gemGuide.upcoming", { level: due, count: dueCount })}</p>}
      {ahead && (
        <div className="gem-list">
          <div className="gem-list-head">
            <span>{tx("overlay.gemGuide.stock")}</span>
            {soon.length > SOON_SHOWN && <span>{tx("overlay.gemGuide.more", { count: soon.length - SOON_SHOWN })}</span>}
          </div>
          <ul>
            {soon.slice(0, SOON_SHOWN).map((g, i) => {
              const gem = gemOf(g);
              const need = gem.uncutLevel ? uncutText(icons, gem, kindOf(g)) : "";
              const when = g.level === due ? "" : tx("overlay.alert.levelUpHead", { level: g.level });
              return <Row key={i} goal={g} label="" icons={icons} level={[when, need].filter(Boolean).join(" · ")} />;
            })}
          </ul>
        </div>
      )}
      {!goal && !ahead && (
        <p className="gem-meta">{later ? tx("overlay.gemGuide.later", { level: later.level, name: gemOf(later).name }) : tx("overlay.gemGuide.none")}</p>
      )}
      {(target || guide.gemSync?.at) && (
        <div className="gem-foot">
          {target && <p><span>{tx("overlay.gemGuide.passiveTarget")}</span> {targetOrder && "#" + targetOrder + " "}{target}</p>}
          {guide.gemSync?.at && (
            <p className="gem-sync-line">
              {guide.gemSync.warning ? tx("overlay.gemGuide.syncPrevious") : tx("overlay.gemGuide.syncConfirmed")}
              {guide.gemSync.level ? " · " + tx("overlay.alert.levelUpHead", { level: guide.gemSync.level }) : ""}
              {" · " + tx("overlay.gemGuide.syncSummary", { skills: guide.gemSync.skills, links: guide.gemSync.links })}
            </p>
          )}
        </div>
      )}
      {warning && <p className="gem-warning" role="status">{warning}</p>}
      <div className="gem-keys">
        {doneKey && goal && <span><kbd>{doneKey}</kbd> {tx("gems.markEquipped")}</span>}
        {nextKey && (undo || now.length > 1) && <span><kbd>{nextKey}</kbd> {undo ? tx("overlay.gemGuide.keyUndo") : tx("overlay.gemGuide.keyNext")}</span>}
        {key && <span><kbd>{key}</kbd> {tx("overlay.guide.closeHint")}</span>}
      </div>
    </section>
  );
}
