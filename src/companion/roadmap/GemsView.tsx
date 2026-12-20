// 스킬 젬: when each planned gem opens up, on a level track and stage by stage.

import { gemStatus, nameOf, nextGemLevel, type GemStatus } from "../../shared/format";
import { GameArt } from "../../shared/GameArt";
import { gemIcon, useIcons, type IconTable } from "../../shared/icons";
import type { Marks, ResolvedPlan, ResolvedSkill } from "../../shared/types";
import { GemShape } from "./parts";

const TONE: Record<GemStatus, "done" | "next" | "later"> = { 완료: "done", 다음: "next", 예정: "later" };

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
  if (g.status === "완료") return g.checked && g.skill.fromLevel >= level ? "✓ 장착 완료" : "✓ 완료";
  if (g.status === "다음") return g.skill.fromLevel <= level ? "● 지금 장착할 차례" : `● 다음 차례 · 레벨 ${g.skill.fromLevel}`;
  return `레벨 ${g.skill.fromLevel}부터`;
}

function Check({ gem, onMark }: { gem: Gem; onMark: (id: string, done: boolean) => void }) {
  return (
    <label className="check rm-gem-check">
      <input type="checkbox" checked={gem.checked} onChange={(e) => onMark(gem.skill.gameId, e.target.checked)} />
      장착 완료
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
  if (gems.length === 0) return <p className="muted">이 빌드에는 젬 계획이 없어요.</p>;

  const levels = [...new Set(gems.map((g) => g.skill.fromLevel))].sort((a, b) => a - b);
  const top = Math.max(2, level, ...levels);
  const at = (lv: number) => ((Math.max(1, lv) - 1) / (top - 1)) * 100;
  const fresh = gems.find((g) => g.status === "다음");
  const counted = [count && `젬 ${count[0]}/${count[1]}`, nextLevel !== null && `다음은 레벨 ${nextLevel}`].filter(Boolean);

  return (
    <div className="rm-gems">
      <section className="rm-panel" aria-label="레벨별 젬">
        <div className="rm-panel-head">
          <h2>레벨별 해금 젬</h2>
          <span className="small muted">{counted.join(" · ")}</span>
        </div>
        <div className="rm-track">
          <div className="rm-track-line" />
          <div className="rm-track-fill" style={{ width: `${at(level)}%` }} />
          {levels.map((lv) => {
            const here = gems.filter((g) => g.skill.fromLevel === lv);
            const tone = here.some((g) => g.status === "다음") ? "next" : here.every((g) => g.status === "완료") ? "done" : "later";
            return (
              <div key={lv} className={`rm-tick tone-${tone}`} style={{ left: `${at(lv)}%` }}>
                <GemShape size={24} tone={tone} />
                <span>Lv. {lv}</span>
              </div>
            );
          })}
          {level > 0 && (
            <div className="rm-now" style={{ left: `${at(level)}%` }}>
              현재 Lv. {level}
            </div>
          )}
        </div>
      </section>

      {fresh && (
        <section className="rm-fresh" aria-label="다음 젬">
          <GemIcon icons={icons} name={fresh.skill.nameEn} size={56} tone="next" />
          <div className="rm-hero-text">
            <p className="rm-callout-kicker">
              레벨 {fresh.skill.fromLevel} · {fresh.skill.fromLevel <= level ? "지금 사용 가능" : "다음 해금 예정"}
            </p>
            <p className="rm-hero-name">{nameOf(fresh.skill)}</p>
            {fresh.skill.supports.length > 0 && (
              <p className="small">보조 젬: {fresh.skill.supports.map((s) => s.nameEn).join(", ")}</p>
            )}
            {fresh.skill.noteKo && <p className="small muted">{fresh.skill.noteKo}</p>}
          </div>
          <Check gem={fresh} onMark={onMark} />
        </section>
      )}

      {plan.stages.map((s, i) => {
        const here = gems.filter((g) => g.stage === i);
        if (here.length === 0) return null;
        const done = here.filter((g) => g.status === "완료").length;
        return (
          <section key={i} className={`rm-chapter${here.some((g) => g.status === "다음") ? " tone-active" : ""}`} aria-label={`${i + 1}단계 젬`}>
            <div className="rm-chapter-head">
              <h2 className="rm-chapter-title">
                {i + 1}단계 · {s.titleKo}{" "}
                <span className="small muted">
                  레벨 {s.levels[0]}~{s.levels[1]}
                </span>
              </h2>
              <span className={`rm-stage-state${done === here.length ? " all" : ""}`}>
                젬 {done}/{here.length}
              </span>
            </div>
            <div className="rm-gem-grid">
              {here.map((g) => (
                <div key={`${g.skill.gameId}-${g.skill.fromLevel}`} className={`rm-gem state-${TONE[g.status]}`}>
                  <GemIcon icons={icons} name={g.skill.nameEn} size={44} tone={TONE[g.status]} />
                  <div className="rm-ach-text">
                    <span className="small dim">
                      레벨 {g.skill.fromLevel}부터 · {g.skill.nameEn}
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
                    {(g.status === "다음" || g.checked) && <Check gem={g} onMark={onMark} />}
                  </div>
                </div>
              ))}
            </div>
          </section>
        );
      })}

      <p className="rm-foot">
        젬 그림은 GGG 이미지 서버에서 불러와요. 그림이 없거나 인터넷이 끊기면 보석 모양으로 보여요 · 지난 레벨의 젬은 자동으로 완료되고, 현재 차례의 젬은 직접 체크할 수 있어요
      </p>
    </div>
  );
}
