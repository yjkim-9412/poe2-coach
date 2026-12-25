import { useState } from "react";
import { tx } from "../../shared/i18n";
// 스킬 젬: a stage's skills with their supports in socket order, what to do now, and how to do it.

import { GemPicture, supportWarning, uncutText } from "../../shared/GemPicture";
import { useIcons, type IconTable } from "../../shared/icons";
import type { BoardGem, BoardSkill, GemState, ResolvedPlan, Roadmap } from "../../shared/types";

/** No skill holds more supports than this in the game. */
const SOCKETS = 5;

const TONE: Record<GemState, "" | "now" | "ahead"> = { now: "now", later: "ahead", add: "ahead", done: "", keep: "", past: "" };
const isTodo = (gem: BoardGem) => TONE[gem.state] !== "";

/** One cell of the board: a skill, or the support in one of its sockets (from 1). */
interface Cell {
  key: string;
  gem: BoardGem;
  skill: BoardSkill;
  hole: number | null;
}

const cellsOf = (skill: BoardSkill, row: number): Cell[] => [
  { key: String(row), gem: skill, skill, hole: null },
  ...skill.supports.map((gem, i) => ({ key: `${row}.${i + 1}`, gem, skill, hole: i + 1 })),
];

function tagText({ gem, skill }: Cell): string {
  switch (gem.state) {
    case "now": return gem.replaces ? tx("roadmap.gems.tag.swap") : tx("roadmap.gems.tag.insert");
    case "add": return gem.replaces ? tx("roadmap.gems.tag.swap") : tx("roadmap.gems.tag.add");
    case "later": return tx("roadmap.gems.tag.later", { level: skill.level });
    case "keep": return tx("roadmap.gems.tag.keep");
    case "past": return tx("roadmap.gems.tag.past");
    case "done": return tx("gems.equipped");
  }
}

function CellButton({ cell, icons, selected, onPick }: { cell: Cell; icons: IconTable | null; selected: boolean; onPick: () => void }) {
  const { gem, hole } = cell;
  return (
    <button type="button" className={`gb-cell ${hole ? "support" : "skill"} state-${gem.state}`} aria-pressed={selected} onClick={onPick}>
      <span className="gb-pic">
        <GemPicture table={icons} gem={gem} support={hole !== null} size={52} ring={TONE[gem.state]} />
        {gem.order && <span className="gb-order">{gem.order}</span>}
      </span>
      <span className="gb-text">
        <span className="gb-name">{gem.name}</span>
        <span className="gb-tag">{tagText(cell)}</span>
      </span>
    </button>
  );
}

function stepsFor({ gem, skill, hole }: Cell, icons: IconTable | null): string[] {
  const kind = hole ? "link" : skill.spirit ? "spirit" : "skill";
  const cut = gem.uncutLevel
    ? [tx("roadmap.gems.step.uncut", { type: tx(`gems.kind.${kind}`), level: gem.uncutLevel }), tx("roadmap.gems.step.pick", { name: gem.name })]
    : [uncutText(icons, gem, kind)];
  const place = !hole
    ? tx("roadmap.gems.step.empty")
    : gem.replaces
      ? tx("roadmap.gems.step.swap", { skill: skill.name, old: gem.replaces.name })
      : tx("roadmap.gems.step.hole", { skill: skill.name, n: hole });
  return [...cut, place];
}

function Detail({ cell, total, icons, onMark }: { cell: Cell; total: number; icons: IconTable | null; onMark: (done: boolean) => void }) {
  const { gem, skill, hole } = cell;
  const old = isTodo(gem) ? gem.replaces : null;
  const warning = hole && isTodo(gem) ? supportWarning(gem, hole, gem.replaces) : null;
  const state = gem.state === "later" ? tx("roadmap.gems.tag.later", { level: skill.level })
    : gem.state === "done" ? tx("gems.equipped") : tx(`roadmap.gems.state.${gem.state}`);
  return (
    <aside className="gb-detail" aria-label={tx("roadmap.gems.panelAria")}>
      <div className={"gb-detail-head " + TONE[gem.state]}>
        <strong>{state}</strong>
        {gem.order && <span>{gem.order} / {total}</span>}
      </div>
      <div className="gb-detail-gem">
        {old && (
          <>
            <span className="gb-old"><GemPicture table={icons} gem={old} support size={48} /></span>
            <span className="gb-arrow" aria-hidden="true">→</span>
          </>
        )}
        <GemPicture table={icons} gem={gem} support={hole !== null} size={old ? 72 : 84} ring={TONE[gem.state]} />
        <div>
          <strong>{gem.name}</strong>
          <span>{hole ? `${skill.name} · ${tx("roadmap.gems.hole", { n: hole })}` : tx(skill.spirit ? "gems.kind.spirit" : "gems.kind.skill")}</span>
        </div>
      </div>
      {gem.state !== "done" && gem.state !== "keep" && (
        <ol>
          {stepsFor(cell, icons).map((step, i) => <li key={i}>{step}</li>)}
        </ol>
      )}
      {warning && <p className="gb-warning">{warning}</p>}
      {(gem.state === "now" || gem.state === "later") && (
        <button type="button" className="primary" onClick={() => onMark(true)}>{tx("gems.markEquipped")}</button>
      )}
      {gem.state === "done" && <button type="button" onClick={() => onMark(false)}>{tx("roadmap.gems.undo")}</button>}
    </aside>
  );
}

/** The current stage; between or past the plan's stages, the last one begun. */
export function startStage(plan: ResolvedPlan, roadmap: Pick<Roadmap, "currentStage" | "level">): number {
  return roadmap.currentStage ?? Math.max(0, plan.stages.filter((s) => s.levels[0] <= roadmap.level).length - 1);
}

export function GemsView({ plan, roadmap, onMark, onSupport }: {
  plan: ResolvedPlan;
  roadmap: Roadmap | null;
  onMark: (skill: string, done: boolean) => void;
  onSupport: (skill: string, support: string, done: boolean) => void;
}) {
  const icons = useIcons();
  const [picked, setPicked] = useState<number | null>(null);
  const [selected, setSelected] = useState<string | null>(null);
  const [onlyChanges, setOnlyChanges] = useState(false);
  if (!roadmap) return <p className="muted">{tx("app.loading")}</p>;
  if (roadmap.gemStages.every((s) => s.skills.length === 0)) return <p className="muted">{tx("roadmap.gems.empty")}</p>;

  // Until a stage is picked, the view follows the character's level.
  const index = Math.min(picked ?? startStage(plan, roadmap), roadmap.gemStages.length - 1);
  const stage = roadmap.gemStages[index];
  const rows = stage.skills.map(cellsOf);
  const cells = rows.flat();
  const todo = cells.filter((c) => isTodo(c.gem));
  const ordered = todo.filter((c) => c.gem.order !== null).sort((a, b) => a.gem.order! - b.gem.order!);
  const cell = cells.find((c) => c.key === selected) ?? ordered[0] ?? todo[0] ?? cells[0];
  const columns = Math.max(SOCKETS, ...stage.skills.map((s) => s.supports.length));

  const later = todo.filter((c) => c.gem.state === "later");
  const head = roadmap.currentStage === index
    ? [
        ordered.length ? tx("roadmap.gems.headNow", { count: ordered.length }) : tx("roadmap.gems.headDone"),
        later.length > 0 && tx("roadmap.gems.headLater", { level: Math.min(...later.map((c) => c.skill.level)), count: later.length }),
      ].filter(Boolean).join(" · ")
    : cells.some((c) => c.gem.state === "past") || plan.stages[index].levels[1] < roadmap.level ? tx("roadmap.gems.headPast")
    : todo.length ? tx("roadmap.gems.headAhead", { count: todo.length }) : tx("roadmap.gems.headSame");

  const shop = new Map<number, number>();
  for (const { gem, hole } of todo) if (hole && gem.uncutLevel) shop.set(gem.uncutLevel, (shop.get(gem.uncutLevel) ?? 0) + 1);

  const mark = ({ gem, skill, hole }: Cell, done: boolean) => {
    if (hole) onSupport(skill.gameId, gem.gameId, done);
    else onMark(skill.gameId, done);
    // On to the next gem to do; an undone one stays in view.
    setSelected(done ? null : cell.key);
  };

  return (
    <div className="rm-gems">
      <div className="gb-top">
        <p className="muted">{tx("roadmap.gems.intro")}</p>
        <span className="small muted">{tx("roadmap.gems.progress", { done: roadmap.gems[0], total: roadmap.gems[1] })}</span>
        <label className="check">
          <input type="checkbox" checked={onlyChanges} onChange={(e) => setOnlyChanges(e.target.checked)} />
          {tx("roadmap.gems.onlyChanges")}
        </label>
      </div>

      <div className="gb-stages" role="group" aria-label={tx("roadmap.gems.stagesAria")}>
        {plan.stages.map((s, i) => {
          const current = roadmap.currentStage === i;
          return (
            <button key={i} type="button" aria-pressed={i === index} className={current ? "current" : s.levels[0] > roadmap.level ? "ahead" : ""}
              onClick={() => { setPicked(i); setSelected(null); }}>
              <span>{tx("roadmap.gems.stageLevels", { start: s.levels[0], end: s.levels[1] })}{current && " · " + tx("roadmap.gems.current")}</span>
              {s.titleKo}
            </button>
          );
        })}
      </div>

      <div className="gb-headline">
        <strong>{head}</strong>
        {shop.size > 0 && (
          <span className="gb-shop">
            <span className="muted">{tx("roadmap.gems.shop")}</span>
            {[...shop].sort(([a], [b]) => a - b).map(([level, count]) => (
              <span key={level}><b>{tx("gems.level", { level })}</b> {tx("roadmap.gems.shopItem", { count })}</span>
            ))}
          </span>
        )}
      </div>

      <div className="gb-body">
        <div className="gb-scroll">
          <div className="gb-board" style={{ "--holes": columns } as React.CSSProperties}>
            <div className="gb-row gb-labels">
              <span>{tx("roadmap.gems.skill")}</span>
              {Array.from({ length: columns }, (_, i) => i + 1).map((n) => (
                <span key={n}>
                  {tx("roadmap.gems.hole", { n })}
                  {(n === 3 || n === 4 || n === 5) && <small>{tx(`gems.orb.${n}`)}</small>}
                </span>
              ))}
            </div>
            {rows.map((row) => (!onlyChanges || row.some((c) => isTodo(c.gem))) && (
              <div key={row[0].key} className="gb-row">
                {row.map((c) => (
                  <CellButton key={c.key} cell={c} icons={icons} selected={c.key === cell?.key} onPick={() => setSelected(c.key)} />
                ))}
                {Array.from({ length: columns + 1 - row.length }, (_, i) => <span key={i} className="gb-none" aria-hidden="true" />)}
              </div>
            ))}
            {stage.gone.length > 0 && (
              <div className="gb-gone">
                <span className="muted">{tx("roadmap.gems.gone")}</span>
                {stage.gone.map((g) => (
                  <span key={g.nameEn}><GemPicture table={icons} gem={g} support={false} size={28} /><s>{g.name}</s></span>
                ))}
              </div>
            )}
          </div>
        </div>
        {cell && <Detail cell={cell} total={ordered.length} icons={icons} onMark={(done) => mark(cell, done)} />}
      </div>

      <p className="rm-foot">{tx("roadmap.gems.footer")}</p>
    </div>
  );
}
