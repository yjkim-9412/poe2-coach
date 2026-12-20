// "이 파일이 맞나요?" (spec 6.6 "처음 한 번은 확인한다"): the one question about a character's PoB file, on the selection
// screen's preview, the 내 장비 sync line and settings › 캐릭터; and the PoB line those two show around it.

import { useEffect, useState } from "react";
import { api, errorText } from "../shared/api";
import { agoText } from "../shared/gear";
import { pobCell } from "../shared/characters";
import type { PobLine, PobProposal } from "../shared/types";
import { StatusLine, type Status } from "./common";

/**
 * The question for character `id`, when the app found a PoB file it has not asked about. [맞아요] confirms exactly the
 * file shown; [다른 파일] (and "비슷한 파일 N개 · 바꾸기") opens the file dialog. Either answer reads the question again,
 * as does a new `stamp` (the page's own data read again). Key it by the character, so an answer or a question never
 * carries over to another.
 */
export function PobQuestion({
  id,
  stamp,
  onAsking,
}: {
  id: string;
  stamp: unknown;
  /** Whether a question is shown now. */
  onAsking?: (asking: boolean) => void;
}) {
  const [proposal, setProposal] = useState<PobProposal | null>(null);
  const [status, setStatus] = useState<Status | null>(null);
  const [busy, setBusy] = useState(false);
  const [reads, setReads] = useState(0);

  useEffect(() => {
    let live = true;
    const show = (p: PobProposal | null) => {
      if (!live) return;
      setProposal(p);
      onAsking?.(p !== null);
    };
    api.pobProposal(id).then(show, () => show(null));
    return () => {
      live = false;
    };
    // A new `onAsking` is no reason to ask again.
  }, [id, stamp, reads]);

  /** `action` resolves to the line to show, or null when nothing changed (the file dialog was closed). */
  const answer = async (action: Promise<string | null>) => {
    setBusy(true);
    try {
      const text = await action;
      if (text !== null) setStatus({ ok: true, text });
    } catch (e) {
      setStatus({ ok: false, text: errorText(e) });
    } finally {
      setBusy(false);
      setReads((n) => n + 1);
    }
  };
  const other = () => void answer(api.choosePobFile(id).then((name) => (name === null ? null : `고른 파일을 연결했어요 · ${name}`)));

  if (!proposal) return <StatusLine status={status} />;
  const pob = [`PoB ${proposal.className}`, proposal.level !== null && `레벨 ${proposal.level}`].filter(Boolean).join(" · ");
  return (
    <div className="pob-ask" role="group" aria-label="PoB 파일 확인">
      <p className="pob-ask-title">이 파일이 맞나요?</p>
      <p>
        <span className="mono">{proposal.fileName}</span>
        <span className="muted">
          {" "}
          · {pob} · {agoText(proposal.savedAt)} 저장
        </span>
      </p>
      {proposal.similar > 0 && (
        <p className="small muted">
          비슷한 파일 {proposal.similar}개 ·{" "}
          <button type="button" className="link" disabled={busy} onClick={other}>
            바꾸기
          </button>
        </p>
      )}
      <div className="row">
        <button
          type="button"
          className="accent"
          disabled={busy}
          onClick={() => void answer(api.confirmPobFile(id, proposal.path).then(() => "이 파일을 연결했어요."))}
        >
          맞아요
        </button>
        <button type="button" disabled={busy} onClick={other}>
          다른 파일
        </button>
      </div>
      <StatusLine status={status} />
    </div>
  );
}

/**
 * Character `id`'s PoB file as `pob` has it ("자동으로 찾음 · 파일 이름 · 바꾸기", "PoB 파일 없음 · 빌드 코드로 동기화 ·
 * 파일 고르기", "파일을 못 찾았어요 · 다른 파일"), with the question when a file waits for [맞아요]. `search`: ask the app
 * to look for a file even when none is linked (the 내 장비 tab is one of the times it looks again, spec 6.6 #7).
 */
export function PobFileLine({ id, pob, stamp, search = false }: { id: string; pob: PobLine; stamp: unknown; search?: boolean }) {
  const [asking, setAsking] = useState(false);
  const [status, setStatus] = useState<Status | null>(null);
  const [busy, setBusy] = useState(false);
  const cell = pobCell(pob);
  const ask = search || cell.kind === "asking" || cell.kind === "notFound";
  const choose = async () => {
    setBusy(true);
    try {
      const name = await api.choosePobFile(id);
      if (name !== null) setStatus({ ok: true, text: `고른 파일을 연결했어요 · ${name}` });
    } catch (e) {
      setStatus({ ok: false, text: errorText(e) });
    } finally {
      setBusy(false);
    }
  };
  return (
    <div className="pob-line">
      {!(ask && asking) && (
        <p>
          <span className={cell.kind === "linked" ? "pob-found" : cell.kind === "notFound" ? "pob-missing" : undefined}>{cell.head}</span>
          {cell.fileName && (
            <>
              {" · "}
              <span className="mono">{cell.fileName}</span>
            </>
          )}
          {cell.action && (
            <>
              {" · "}
              <button type="button" className="link" disabled={busy} onClick={() => void choose()}>
                {cell.action}
              </button>
            </>
          )}
        </p>
      )}
      {cell.note && <p className="small muted">{cell.note}</p>}
      {ask && <PobQuestion key={id} id={id} stamp={stamp} onAsking={setAsking} />}
      <StatusLine status={status} />
    </div>
  );
}
