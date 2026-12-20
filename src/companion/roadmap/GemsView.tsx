import { tx } from "../../shared/i18n";
// 스킬 젬: when each planned gem opens up, on a level track and stage by stage.

import { gemStatus, nameOf, nextGemLevel, type GemStatus } from "../../shared/format";
import { GameArt } from "../../shared/GameArt";
import { gemIcon, useIcons, type IconTable } from "../../shared/icons";
import type { Marks, ResolvedPlan, ResolvedSkill } from "../../shared/types";
import { GemShape } from "./parts";

/** The gem's own picture, dimmed while it is still ahead; the drawn gem shape without one. */
function GemIcon({ icons, name, size, tone }: { icons: IconTable | null; name: string; size: number; tone: "done" | "next" | "later" }) {
  const dim = tone === "later" ? { opacity: 0.45, filter: "grayscale(0.7)" } : undefined;
  return <GameArt src={gemIcon(icons, name)} size={size} style={dim} fallback={<GemShape size={size} tone={tone} />} />;
}

interface Gem {
  skill: ResolvedSkill;
  stage: number;
  status: GemStatus;
  checked: boolean;
}

function badge(g: Gem, level: number): string {
  if (g.status === "done") return g.checked && g.skill.fromLevel >= level ? tx("roadmap.gems.badgeEquipped") : tx("roadmap.gems.badgeDone");
  if (g.status === "next") return g.skill.fromLevel <= level ? tx("roadmap.gems.badgeEquipNow") : tx("roadmap.gems.badgeNextUp", { level: g.skill.fromLevel });
  return tx("roadmap.gems.badgeLater", { level: g.skill.fromLevel });
}

function Check({ gem, onMark }: { gem: Gem; onMark: (id: string, done: boolean) => void }) {
  return (
    <label className="check rm-gem-check">
      <input type="checkbox" checked={gem.checked} onChange={(e) => onMark(gem.skill.gameId, e.target.checked)} />
      {tx("roadmap.gems.equippedCheckbox")}
    </label>
  );
}

/** `count`: the app's [equipped, all] (`Roadmap.gems`), the number the character cards show too; none while loading. */
export function GemsView({
  plan,
  marks,
  level,
  count,
  onMark,
}: {
  plan: ResolvedPlan;
  marks: Marks;
  level: number;
  count: [number, number] | null;
  onMark: (id: string, done: boolean) => void;
}) {
  const icons = useIcons();
  const nextLevel = nextGemLevel(plan.stages.flatMap((s) => s.skills.map((k) => k.fromLevel)), level);
  const gems: Gem[] = plan.stages.flatMap((s, stage) =>
    [...s.skills]
      .sort((a, b) => a.fromLevel - b.fromLevel)
      .map((skill) => {
        const checked = marks.gems_done.includes(skill.gameId);
        return { skill, stage, checked, status: gemStatus(level, skill.fromLevel, checked, nextLevel) };
      }),
  );
  if (gems.length === 0) return <p className="muted">{tx("roadmap.gems.empty")}</p>;

  const levels = [...new Set(gems.map((g) => g.skill.fromLevel))].sort((a, b) => a - b);
  const top = Math.max(2, level, ...levels);
  const at = (lv: number) => ((Math.max(1, lv) - 1) / (top - 1)) * 100;
  const fresh = gems.find((g) => g.status === "next");
  const counted = [
    count && tx("roadmap.gems.progress", { done: count[0], total: count[1] }),
    nextLevel !== null && tx("roadmap.gems.nextLevel", { level: nextLevel }),
  ].filter(Boolean);

  return (
    <div className="rm-gems">
      <section className="rm-panel" aria-label={tx("roadmap.gems.trackAria")}>
        <div className="rm-panel-head">
          <h2>{tx("roadmap.gems.trackHeading")}</h2>
          <span className="small muted">{counted.join(" · ")}</span>
        </div>
        <div className="rm-track">
          <div className="rm-track-line" />
          <div className="rm-track-fill" style={{ width: `${at(level)}%` }} />
          {levels.map((lv) => {
            const here = gems.filter((g) => g.skill.fromLevel === lv);
            const tone = here.some((g) => g.status === "next") ? "next" : here.every((g) => g.status === "done") ? "done" : "later";
            return (
              <div key={lv} className={`rm-tick tone-${tone}`} style={{ left: `${at(lv)}%` }}>
                <GemShape size={24} tone={tone} />
                <span>{tx("app.chips.level", { level: lv })}</span>
              </div>
            );
          })}
          {level > 0 && (
            <div className="rm-now" style={{ left: `${at(level)}%` }}>
              {tx("roadmap.gems.currentLevel", { level })}
            </div>
          )}
        </div>
      </section>

      {fresh && (
        <section className="rm-fresh" aria-label={tx("roadmap.gems.nextSectionAria")}>
          <GemIcon icons={icons} name={fresh.skill.nameEn} size={56} tone="next" />
          <div className="rm-hero-text">
            <p className="rm-callout-kicker">
              {tx(fresh.skill.fromLevel <= level ? "roadmap.gems.availableNow" : "roadmap.gems.unlocksNext", { level: fresh.skill.fromLevel })}
            </p>
            <p className="rm-hero-name">{nameOf(fresh.skill)}</p>
            {fresh.skill.supports.length > 0 && (
              <p className="small">{tx("roadmap.gems.supportList", { list: fresh.skill.supports.map((s) => s.nameEn).join(", ") })}</p>
            )}
            {fresh.skill.noteKo && <p className="small muted">{fresh.skill.noteKo}</p>}
          </div>
          <Check gem={fresh} onMark={onMark} />
        </section>
      )}

      {plan.stages.map((s, i) => {
        const here = gems.filter((g) => g.stage === i);
        if (here.length === 0) return null;
        const done = here.filter((g) => g.status === "done").length;
        return (
          <section key={i} className={`rm-chapter${here.some((g) => g.status === "next") ? " tone-active" : ""}`} aria-label={tx("roadmap.gems.stageAria", { stage: i + 1 })}>
            <div className="rm-chapter-head">
              <h2 className="rm-chapter-title">
                {tx("roadmap.gems.stageHeading", { stage: i + 1, title: s.titleKo })}
                <span className="small muted">
                  {tx("roadmap.gems.stageLevels", { start: s.levels[0], end: s.levels[1] })}
                </span>
              </h2>
              <span className={`rm-stage-state${done === here.length ? " all" : ""}`}>
                {tx("roadmap.gems.stageCount", { done, total: here.length })}
              </span>
            </div>
            <div className="rm-gem-grid">
              {here.map((g) => (
                <div key={`${g.skill.gameId}-${g.skill.fromLevel}`} className={`rm-gem state-${g.status}`}>
                  <GemIcon icons={icons} name={g.skill.nameEn} size={44} tone={g.status} />
                  <div className="rm-ach-text">
                    <span className="small dim">
                      {tx("roadmap.gems.fromLevel", { level: g.skill.fromLevel, name: g.skill.nameEn })}
                    </span>
                    <span className="rm-ach-name">{nameOf(g.skill)}</span>
                    {g.skill.supports.length > 0 && (
                      <span className="rm-supports">
                        {g.skill.supports.map((p) => (
                          <span key={p.gameId}>
                            <GameArt src={gemIcon(icons, p.nameEn)} size={18} fallback={<i aria-hidden="true" />} />
                            {p.nameEn}
                          </span>
                        ))}
                      </span>
                    )}
                    <span className="rm-badge">{badge(g, level)}</span>
                    {(g.status === "next" || g.checked) && <Check gem={g} onMark={onMark} />}
                  </div>
                </div>
              ))}
            </div>
          </section>
        );
      })}

      <p className="rm-foot">
        {tx("roadmap.gems.footer")}
      </p>
    </div>
  );
}
