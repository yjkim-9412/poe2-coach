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
import { SyncBar } from "./gear/SyncBar";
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
  const [asking, setAsking] = useState<Partial<Record<GearSlot, boolean>>>({});
  // The sync time whose changes the player has looked at.
  const [seenAt, setSeenAt] = useState<number | null>(null);
  const [reviewErrors, setReviewErrors] = useState<Partial<Record<GearSlot, string>>>({});
  const side = useRef<HTMLDivElement>(null);

  const take = (next: GearState) => {
    setState(next);
    setSelected((cur) => (next.view && (cur === null || next.last?.outcome.kind === "changed") ? firstSlot(next.view.slots) : cur));
  };

  useEffect(() => {
    gearApi.getGear().then(take, (e) => setError(errorText(e)));
    api.getPlan().then(setPlan, () => setPlan(null));
  }, []);
  useEvent<GearState>(GEAR_CHANGED, take);
  useEvent<unknown>("builds-changed", () => {
    api.getPlan().then(setPlan, () => setPlan(null));
    gearApi.getGear().then(setState, (e) => setError(errorText(e)));
  });

  if (!state) {
    return error ? <p className="message error">{error}</p> : <p className="muted">불러오는 중…</p>;
  }

  const sync = async () => {
    setSyncing(true);
    setError(null);
    try {
      take(await gearApi.syncNow());
    } catch (e) {
      setError(errorText(e));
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
    setAsking((a) => ({ ...a, [slot]: true }));
    setReviewErrors((r) => ({ ...r, [slot]: undefined }));
    try {
      const review = await gearApi.review(slot, again);
      setState((s) => (s ? { ...s, reviews: { ...s.reviews, [slot]: review } } : s));
    } catch (e) {
      setReviewErrors((r) => ({ ...r, [slot]: errorText(e) }));
    } finally {
      setAsking((a) => ({ ...a, [slot]: false }));
    }
  };

  const view = state.view;
  const bar = syncBar(state, syncing, Date.now(), seenAt !== null && seenAt === state.last?.at);
  const chosen = view?.slots.find((s) => s.slot === selected) ?? null;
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
      />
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
                asking={!!asking[chosen.slot]}
                error={reviewErrors[chosen.slot] ?? null}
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
