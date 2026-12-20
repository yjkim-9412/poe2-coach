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
    <small className="uncut-level" aria-label={`${gem.name}에 필요한 미가공 ${type} 젬 최소 ${n}레벨`}>
      젬 Lv.{n}+
    </small>
  );
}

function GemRow({ goal, selected, level, icons }: { goal: GemGoal; selected: boolean; level: number; icons: IconTable | null }) {
  const type = !goal.needSkill ? "link" : goal.spirit ? "spirit" : "skill";
  const primary = goal.needSkill ? goal : goal.supports[0] ?? goal;
  const extra = goal.needSkill ? goal.supports : goal.supports.slice(1);
  const remaining = goal.level - level;
  const kind = { link: "보조", skill: "스킬", spirit: "정신력" }[type];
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
            {goal.needSkill && <b>보조</b>}
            {extra.map((s, i) => (
              <span key={s.nameEn + i}>
                <GemArt table={icons} gem={s} size={20} />{s.name}<UncutLevel gem={s} type="보조" />
              </span>
            ))}
          </span>
        )}
        {!goal.needSkill && <span className="gem-parent">↳ <GemArt table={icons} gem={goal} size={18} />{goal.name}에 연결</span>}
        {selected && goal.hint && <span>{goal.hint}</span>}
      </div>
      <div className="gem-due">
        <small>캐릭터</small>
        <span>Lv.{goal.level}</span>
        {remaining > 0 ? <b>+{remaining}레벨</b> : remaining === 0 && <b>지금</b>}
      </div>
    </li>
  );
}

const PAGE_SIZE = 2;
function Group({ board, soon, cursor, icons }: { board: GemBoard; soon: boolean; cursor: number; icons: IconTable | null }) {
  const goals = soon ? board.soon : board.now;
  const title = soon ? "곧 찍을 젬" : "지금 찍을 젬";
  const index = cursor - (soon ? board.now.length : 0);
  const start = index < 0 || index >= goals.length ? 0 : Math.floor(index / PAGE_SIZE) * PAGE_SIZE;
  const items = goals.slice(start, start + PAGE_SIZE);
  return (
    <div className={soon ? "gem-section soon" : "gem-section now"}>
      <div className="gem-heading">
        <strong>{title}</strong>
        <span>{goals.length > PAGE_SIZE && (start + 1) + "–" + (start + items.length) + " / "}{goals.length}묶음</span>
      </div>
      {items.length > 0 ? (
        <ul aria-label={title}>
          {items.map((goal, i) => (
            <GemRow key={goal.name + goal.level + i} goal={goal} icons={icons} level={board.level} selected={index === start + i} />
          ))}
        </ul>
      ) : (
        <p className="gem-empty">
          {!soon ? "지금 필요한 젬을 모두 확인했어요." : board.later ? (
            <>3레벨 안에 없음 · 다음 예정 Lv.{board.later.level}<br />{board.later.needSkill
              ? <>{board.later.name} <UncutLevel gem={board.later} type={board.later.spirit ? "정신력" : "스킬"} /></>
              : <>{board.later.name} 보조 · {board.later.supports.map(s => (
                  <span key={s.nameEn}> {s.name} <UncutLevel gem={s} type="보조" /></span>
                ))}</>}</>
          ) : "3레벨 안에 예정된 젬이 없어요."}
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
    <section className="card gem-guide" aria-label="젬 육성 가이드">
      <div className="card-head">
        <CompassIcon size={16} color="var(--accent)" />
        <span className="who">{guide.levelUp ? "레벨업 · 젬 가이드" : "젬 가이드"}</span>
        <span className="when"><span role="timer" aria-live="off">{guideTime(guide)}</span>{key && <> · <kbd>{key}</kbd> 닫기</>}</span>
      </div>
      <p className="card-title">{title}</p>
      {guide.gemSync?.at && (
        <p className="gem-sync-line">
          {guide.gemSync.warning ? "이전 장착 기록" : "장착 확인"}
          {guide.gemSync.level ? ` · Lv.${guide.gemSync.level}` : ""}
          {" · 스킬 "}{guide.gemSync.skills}개 · 보조 연결 {guide.gemSync.links}개
        </p>
      )}
      <Group board={board} icons={icons} cursor={selected} soon={false} />
      <Group board={board} icons={icons} cursor={selected} soon />
      {target && <p className="gem-passive"><span>패시브 목표</span><strong>{targetOrder && "#" + targetOrder + " "}{target}</strong></p>}
      {warning && <p className="gem-warning" role="status">{warning}</p>}
      {undo && <p className="gem-success" role="status">✓ {undo} 묶음 완료</p>}
      {(count > 0 || undo) && (
        <div className="gem-keys">
          {nextKey && (count > 1 || undo) && <span><kbd>{nextKey}</kbd> {undo ? "계속" : "다음"}</span>}
          {doneKey && (canMark || undo) && <span><kbd>{doneKey}</kbd> {undo ? "완료 취소" : "묶음 완료"}</span>}
          {!canMark && !undo && <span>예정 · 미리 보기</span>}
        </div>
      )}
    </section>
  );
}
