// 내 장비 (design 2026-12-20): the gear a PoB code, a watched XML file or saved evaluations give, each slot's
// instant verdict from the app, resistances, what to change first, and an AI review item by item.

import { useEffect, useRef, useState } from "react";
import { api, errorText } from "../shared/api";
import { autoLine, extrasLine, sourceLine, syncBar, type GearSlot, type GearState, type SlotView } from "../shared/gear";
import { GEAR_CHANGED, gearApi } from "../shared/gearApi";
import type { ResolvedPlan } from "../shared/types";
import { useEvent } from "../shared/useEvent";
import { Priorities, ResistTable } from "./gear/ResistTable";
import { SidePanel } from "./gear/SidePanel";
import { SlotGrid } from "./gear/SlotGrid";
import { GemSyncStatus } from "./GemSyncStatus";
import { SyncBar } from "./gear/SyncBar";
import { PobFileLine } from "./PobQuestion";
import "./gear/gear.css";

/** The slot to open first: a changed one, else one to replace, else the weapon. */
function firstSlot(slots: SlotView[]): GearSlot {
  return (slots.find((s) => s.changed) ?? slots.find((s) => s.verdict === "poor") ?? slots[0])?.slot ?? "weapon";
}

export function GearTab({ onOpenSettings }: { onOpenSettings: () => void }) {
  const [state, setState] = useState<GearState | null>(null);
  const [plan, setPlan] = useState<ResolvedPlan | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [syncing, setSyncing] = useState(false);
  const [selected, setSelected] = useState<GearSlot | null>(null);
  // Per slot: an AI review on its way, or the error it ended with.
  const [asks, setAsks] = useState<Partial<Record<GearSlot, "asking" | { error: string }>>>({});
  // The sync time whose changes the player has looked at.
  const [seenAt, setSeenAt] = useState<number | null>(null);
  const side = useRef<HTMLDivElement>(null);

  const take = (next: GearState) => {
    setState(next);
    setSelected((cur) => (next.view && (cur === null || next.last?.outcome.kind === "changed") ? firstSlot(next.view.slots) : cur));
  };

  // The verdicts depend on the chosen build, so both are loaded again when the builds change; that reload
  // keeps the slot the player picked.
  const load = (apply: (next: GearState) => void) => {
    gearApi.getGear().then(apply, (e) => setError(errorText(e)));
    api.getPlan().then(setPlan, () => setPlan(null));
  };
  useEffect(() => load(take), []);
  useEvent<GearState>(GEAR_CHANGED, take);
  useEvent<unknown>("builds-changed", () => load(setState));

  if (!state) {
    return error ? <p className="message error">{error}</p> : <p className="muted">불러오는 중…</p>;
  }

  // Each write carries the character this tab shows (`state.id`); refused once another is current, it reads again.
  const sync = async () => {
    setSyncing(true);
    setError(null);
    try {
      take(await gearApi.syncNow(state.id));
    } catch (e) {
      setError(errorText(e));
      load(take);
    } finally {
      setSyncing(false);
    }
  };
  const showChanges = () => {
    if (state.view) setSelected(firstSlot(state.view.slots));
    setSeenAt(state.last?.at ?? null);
    side.current?.scrollIntoView({ behavior: "smooth", block: "nearest" });
  };
  const ask = async (slot: GearSlot, again: boolean) => {
    setAsks((a) => ({ ...a, [slot]: "asking" }));
    try {
      const review = await gearApi.review(state.id, slot, again);
      setState((s) => (s ? { ...s, reviews: { ...s.reviews, [slot]: review } } : s));
      setAsks((a) => ({ ...a, [slot]: undefined }));
    } catch (e) {
      setAsks((a) => ({ ...a, [slot]: { error: errorText(e) } }));
    }
  };

  const view = state.view;
  const bar = syncBar(state, syncing, Date.now(), seenAt !== null && seenAt === state.last?.at);
  const chosen = view?.slots.find((s) => s.slot === selected) ?? null;
  const chosenAsk = chosen ? asks[chosen.slot] : undefined;
  const extras = view && extrasLine(view);

  return (
    <div className="gr">
      <div>
        <p className="kicker">
          {plan ? `목표 빌드 · ${plan.plan.name} · 기준 패치 ${plan.plan.patch}` : "목표 빌드를 고르면 장비마다 판단해요"}
          {view?.stageKo && ` · ${view.stageKo} 기준`}
        </p>
        <h1 className="page-title">내 장비</h1>
      </div>

      <SyncBar
        bar={bar}
        source={view ? sourceLine(view, state.settings) : null}
        auto={autoLine(state.settings)}
        onButton={() => (bar.button.action === "showChanges" ? showChanges() : void sync())}
        onOpenSettings={onOpenSettings}
      >
        <PobFileLine id={state.id} pob={state.pob} stamp={state} search />
      </SyncBar>
      <GemSyncStatus sync={state.gemSync} />
      {error && (
        <p className="message error" role="alert">
          {error}
        </p>
      )}

      {view ? (
        <div className="gr-body">
          <div className="gr-left">
            <SlotGrid slots={view.slots} selected={selected} hideChanges={syncing} onPick={setSelected} />
            {extras && <p className="gr-note">{extras}</p>}
            <div className="gr-halves">
              <ResistTable table={view.resists} />
              <Priorities priorities={view.priorities} keyItems={view.keyItemsKo} onPick={(p) => setSelected(p.slot)} />
            </div>
          </div>
          <div ref={side} className="gr-right">
            {chosen && (
              <SidePanel
                slot={chosen}
                review={state.reviews[chosen.slot] ?? { state: "none" }}
                asking={chosenAsk === "asking"}
                error={typeof chosenAsk === "object" ? chosenAsk.error : null}
                onAsk={(again) => void ask(chosen.slot, again)}
              />
            )}
          </div>
        </div>
      ) : (
        <div className="panel gr-empty">
          <p className="head">장비를 아직 가져오지 않았어요</p>
          <p className="line">
            pob.co.kr(확장 설치 후 카카오 로그인)에서 내 캐릭터를 불러와 '코드 복사'를 누른 뒤 위의 '지금 동기화'를 눌러요. 앱은 그때
            클립보드를 한 번만 읽어요.
          </p>
          <p className="line">Path of Building의 .xml 파일을 지켜보게 하려면 설정 › 장비 동기화에서 파일을 골라요.</p>
        </div>
      )}
    </div>
  );
}
