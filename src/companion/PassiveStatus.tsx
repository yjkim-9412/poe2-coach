import type { Marks } from "../shared/types";

export function PassiveStatus({ marks }: { marks: Marks }) {
  const p = marks.passive;
  if (!p) return null;
  return (
    <div className="passive-status small" role="status">
      <p>
        <strong>{p.warning ? "패시브 동기화 확인 필요" : p.watching ? "패시브 로그 연동 중" : "패시브 로그 대기 중"}</strong>
        {p.imported && (marks.character?.level ? ` · PoB Lv.${marks.character.level}` : " · PoB 트리")}
        {p.count > 0 && ` · 로그 반영 ${p.count}개`}
        {p.latest && ` · 최근 ${p.latest}`}
        {p.time && ` (${p.time})`}
      </p>
      {p.warning ? <p className="message error">{p.warning}</p> : !p.watching ? (
        <p className="muted">게임 로그에서 캐릭터의 레벨업을 확인한 뒤 새로 찍은 노드를 반영해요.</p>
      ) : !p.imported && (
        <p className="muted">로그로 확인한 변경만 표시해요. 전체 트리를 맞추려면 최신 PoB 코드를 가져오세요.</p>
      )}
    </div>
  );
}
