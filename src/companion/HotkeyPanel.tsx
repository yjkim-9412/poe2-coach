import { useEffect, useState } from "react";
import { api, errorText, type HotkeyStatus } from "../shared/api";

/** Registration is only active inside the game. Keep the last result readable after Alt+Tab. */
export function HotkeyPanel() {
  const [status, setStatus] = useState<HotkeyStatus | null>(null);
  const [error, setError] = useState("");
  useEffect(() => {
    let done = false;
    let timer: number | undefined;
    async function refresh() {
      try {
        const value = await api.hotkeyStatus();
        if (!done) {
          setStatus(value);
          setError("");
        }
      } catch (e) {
        if (!done) setError(errorText(e));
      }
      if (!done) timer = window.setTimeout(refresh, 1500);
    }
    void refresh();
    return () => {
      done = true;
      window.clearTimeout(timer);
    };
  }, []);

  if (error) return <p className="message error">{error}</p>;
  return status ? <HotkeyDetails status={status} /> : null;
}

export function HotkeyDetails({ status }: { status: HotkeyStatus }) {
  const mismatch = status.gameElevated === true && status.coachElevated === false;
  const tried = status.registered.length > 0 || status.failures.length > 0;
  return (
    <div className={mismatch || status.failures.length ? "panel warn small" : "panel small"}>
      <p className="head">
        {status.inFront ? "게임 창 활성" : "단축키 대기 중"} · 오버레이 {status.hidden ? "숨김" : "켜짐"}
      </p>
      <p className="line">
        {tried
          ? `최근 게임 창에서 등록한 키 · ${status.registered.join(", ") || "없음"}`
          : "게임 창을 앞으로 가져오면 단축키를 등록해요. 다른 창에서는 해제해요."}
      </p>
      {status.failures.map((failure) => (
        <details key={failure}>
          <summary className="message error">{failure.split(" · ")[0]}</summary>
          <p className="line">{failure}</p>
        </details>
      ))}
      {status.failures.length > 0 && (
        <p>다른 프로그램에서 같은 키를 쓰는지 확인해 주세요. 게임이 앞에 있으면 다시 시도해요.</p>
      )}
      {mismatch && (
        <p>
          게임은 관리자 권한, 코치는 일반 권한으로 실행 중이라 키 입력을 받지 못할 수 있어요.
          단축키가 안 되면 아이템 평가 탭에서 클립보드 빠른 평가를 사용하거나, 코치를 트레이에서 종료한 뒤
          같은 권한으로 실행해 주세요. 코치가 실행하는 AI 도구에도 같은 권한이 적용돼요.
        </p>
      )}
      <p className="line">최근 단축키 입력 · {status.lastPress ?? "없음"}</p>
      {status.lastEval && <p className="line">단축키 평가 · {status.lastEval}</p>}
    </div>
  );
}
