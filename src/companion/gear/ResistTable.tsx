import { tx } from "../../shared/i18n";
import { markTone, type Priority, type ResistTable as Table } from "../../shared/gear";

export function ResistTable({ table }: { table: Table }) {
  return (
    <section className="gr-half">
      <div className="gr-h-row">
        <h2>{tx("gear.resistTable.heading")}</h2>
        <span className={`gr-badge ${table.source === "pob" ? "good" : "warn"}`}>{table.sourceKo}</span>
      </div>
      <table className="gr-table">
        <thead>
          <tr>
            <th scope="col">{tx("gear.resistTable.colElement")}</th>
            <th scope="col">{tx("gear.resistTable.colCurrent")}</th>
            <th scope="col">{tx("gear.resistTable.colToCap")}</th>
            <th scope="col">{tx("gear.resistTable.colStatus")}</th>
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
        {tx("gear.resistTable.note")}
      </p>
    </section>
  );
}

/** 먼저 바꿀 곳, and the build's key items worn. */
export function Priorities({ priorities, keyItems, onPick }: { priorities: Priority[]; keyItems: string | null; onPick: (p: Priority) => void }) {
  return (
    <section className="gr-half">
      <h2>{tx("gear.priorities.heading")}</h2>
      {priorities.length === 0 ? (
        <p className="gr-note">{tx("gear.priorities.empty")}</p>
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
