import { tx } from "../shared/i18n";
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
    return error ? <p className="message error">{error}</p> : <p className="muted">{tx("app.loading")}</p>;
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
          {plan ? tx("gear.kickerWithPlan", { name: plan.plan.name, patch: plan.plan.patch }) : tx("gear.kickerNoPlan")}
          {view?.stageKo && tx("gear.kickerStage", { stage: view.stageKo })}
        </p>
        <h1 className="page-title">{tx("gear.title")}</h1>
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
          <p className="head">{tx("gear.emptyTitle")}</p>
          <p className="line">
            {tx("gear.emptyLineCode")}

          </p>
          <p className="line">{tx("gear.emptyLineFile")}</p>
        </div>
      )}
    </div>
  );
}
