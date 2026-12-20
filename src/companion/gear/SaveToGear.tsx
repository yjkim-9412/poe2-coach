import { useState } from "react";
import { errorText } from "../../shared/api";
import { ro } from "../../shared/gear";
import { gearApi } from "../../shared/gearApi";

/** ③ "내 장비로 저장" under an evaluated item: it goes into its slot on the 내 장비 tab. */
export function SaveToGear({ at }: { at: string }) {
  const [state, setState] = useState<{ kind: "idle" | "saving" } | { kind: "done" | "error"; text: string }>({ kind: "idle" });

  const save = async () => {
    setState({ kind: "saving" });
    try {
      const part = await gearApi.saveEvaluated(at);
      setState({ kind: "done", text: `내 장비 › ${part}${ro(part)} 저장했어요.` });
    } catch (e) {
      setState({ kind: "error", text: errorText(e) });
    }
  };

  return (
    <div className="row">
      <button type="button" onClick={() => void save()} disabled={state.kind === "saving"}>
        {state.kind === "saving" ? "저장하는 중…" : "내 장비로 저장"}
      </button>
      {(state.kind === "done" || state.kind === "error") && (
        <span className="small muted" style={state.kind === "error" ? { color: "var(--error-text)" } : undefined} role="status">
          {state.text}
        </span>
      )}
    </div>
  );
}
