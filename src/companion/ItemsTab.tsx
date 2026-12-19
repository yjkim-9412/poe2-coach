import { useCallback, useEffect, useState } from "react";
import { api, onEvent } from "../shared/api";
import { fitLabel, NO_ORB, openSlotsText } from "../shared/format";
import type { ItemEval, ModReason } from "../shared/types";

function when(at: string): string {
  const d = new Date(at);
  return Number.isNaN(d.getTime())
    ? ""
    : d.toLocaleString("ko-KR", { month: "numeric", day: "numeric", hour: "2-digit", minute: "2-digit" });
}

function ModList({ title, mods }: { title: string; mods: ModReason[] }) {
  if (mods.length === 0) return null;
  return (
    <>
      <h4>{title}</h4>
      <ul>
        {mods.map((m) => (
          <li key={m.mod_text}>
            <strong>{m.mod_text}</strong> — {m.reason}
          </li>
        ))}
      </ul>
    </>
  );
}

function Detail({ e }: { e: ItemEval }) {
  const v = e.verdict;
  const item = e.item;
  return (
    <div className="detail">
      <p>{v.summary}</p>
      <ModList title="좋은 옵션" mods={v.good_mods} />
      <ModList title="아쉬운 옵션" mods={v.weak_mods} />
      <h4>오브</h4>
      <p>{v.orb === NO_ORB ? "쓸 오브가 없었어요." : `${v.orb}${v.orb_reason ? ` — ${v.orb_reason}` : ""}`}</p>
      <h4>아이템</h4>
      <p className="small muted">
        {item.itemClass}
        {item.itemLevel !== null && ` · 아이템 레벨 ${item.itemLevel}`}
        {item.quality !== null && ` · 퀄리티 ${item.quality}%`}
        {item.corrupted && " · 타락"} · {openSlotsText(e.openSlots)}
      </p>
      <ul className="small">
        {item.implicits.map((m) => (
          <li key={`i-${m}`}>{m} (고정)</li>
        ))}
        {item.explicits.map((m, i) => (
          <li key={i}>
            {m.text.split("\n").join(" / ")}
            {m.affix && ` (${m.affix === "prefix" ? "접두어" : "접미어"}${m.tier !== null ? ` ${m.tier}등급` : ""})`}
          </li>
        ))}
      </ul>
      <p className="small muted">
        {e.build ?? "빌드 없음"} · {e.stage} 기준
      </p>
    </div>
  );
}

/** Items evaluated with the evaluation key, newest first. */
export function ItemsTab() {
  const [evals, setEvals] = useState<ItemEval[] | null>(null);
  const refresh = useCallback(() => void api.listItemEvals().then(setEvals), []);

  useEffect(() => {
    refresh();
    const stop = onEvent("items-changed", refresh);
    return () => void stop.then((s) => s());
  }, [refresh]);

  return (
    <section className="section">
      <h2>아이템 평가</h2>
      <p className="muted small">
        게임에서 아이템에 마우스를 올리고 Ctrl+Alt+C를 누른 뒤 평가 키(기본 F2)를 누르면, 지금 빌드 단계의 기준으로 평가해요.
      </p>
      {evals?.length === 0 && <p className="muted">아직 평가한 아이템이 없어요.</p>}
      <div className="list">
        {evals?.map((e) => (
          <details key={e.at} className="panel">
            <summary>
              <span className="head">{e.item.name ? `${e.item.name} (${e.item.base})` : e.item.base}</span>
              <span className={`fit fit-${e.verdict.verdict}`}>{fitLabel(e.verdict.verdict)}</span>
              <span className="line">{when(e.at)}</span>
            </summary>
            <Detail e={e} />
          </details>
        ))}
      </div>
    </section>
  );
}
