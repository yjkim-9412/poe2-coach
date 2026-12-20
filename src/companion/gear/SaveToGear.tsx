import { tx, language } from "../../shared/i18n";
import { useState } from "react";
import { ro } from "../../shared/gear";
import { gearApi } from "../../shared/gearApi";
import { statusOf, StatusLine, type Status } from "../common";

/** ③ "내 장비로 저장" under an evaluated item: it goes into its slot on the 내 장비 tab. */
export function SaveToGear({ at }: { at: string }) {
  const [saving, setSaving] = useState(false);
  const [status, setStatus] = useState<Status | null>(null);

  const save = async () => {
    setSaving(true);
    setStatus(await statusOf(gearApi.saveEvaluated(at).then((part) => tx("gear.saveToGear.saved", { part, particle: language() === "ko" ? ro(part) : "" }))));
    setSaving(false);
  };

  return (
    <>
      <button type="button" onClick={() => void save()} disabled={saving}>
        {saving ? tx("gear.saveToGear.saving") : tx("gear.saveToGear.button")}
      </button>
      <StatusLine status={status} />
    </>
  );
}
