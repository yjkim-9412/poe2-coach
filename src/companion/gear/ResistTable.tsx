import { markTone, type Priority, type ResistTable as Table } from "../../shared/gear";

export function ResistTable({ table }: { table: Table }) {
  return (
    <section className="gr-half">
      <div className="gr-h-row">
        <h2>저항</h2>
        <span className={`gr-badge ${table.source === "pob" ? "good" : "warn"}`}>{table.sourceKo}</span>
      </div>
      <table className="gr-table">
        <thead>
          <tr>
            <th scope="col">원소</th>
            <th scope="col">지금 값</th>
            <th scope="col">최대 75%까지</th>
            <th scope="col">판단</th>
          </tr>
        </thead>
        <tbody>
          {table.rows.map((r) => (
            <tr key={r.element}>
              <th scope="row">{r.labelKo}</th>
              <td>{r.shown}%</td>
              <td>{r.gapKo}</td>
              <td className={`gr-mark ${markTone(r.mark)} ${r.mark === "urgent" ? "strong" : ""}`}>{r.markKo}</td>
            </tr>
          ))}
        </tbody>
      </table>
      <p className="gr-note">
        빌드 코드에 PoB가 계산한 값이 있으면 그 값을 써요. 없으면 장비 옵션만 더하고, 표시를 '장비만 · 패시브 빠짐'으로 바꿔요.
      </p>
    </section>
  );
}

/** 먼저 바꿀 곳, and the build's key items worn. */
export function Priorities({ priorities, keyItems, onPick }: { priorities: Priority[]; keyItems: string | null; onPick: (p: Priority) => void }) {
  return (
    <section className="gr-half">
      <h2>먼저 바꿀 곳</h2>
      {priorities.length === 0 ? (
        <p className="gr-note">지금 단계에서 급하게 바꿀 장비가 없어요.</p>
      ) : (
        <ol className="gr-first">
          {priorities.map((p) => (
            <li key={p.slot}>
              <button type="button" className="gr-link strong" onClick={() => onPick(p)}>
                {p.partKo}
              </button>{" "}
              — {p.textKo}
            </li>
          ))}
        </ol>
      )}
      {keyItems && <p className="gr-key">{keyItems}</p>}
    </section>
  );
}
