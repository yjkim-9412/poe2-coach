import { tx } from "../../shared/i18n";
import { useEffect, useState } from "react";
import { errorText } from "../../shared/api";
import { methodOptions, settingsSteps, type GearSettings, type GearState, type SyncSource } from "../../shared/gear";
import { GEAR_CHANGED, gearApi } from "../../shared/gearApi";
import { useEvent } from "../../shared/useEvent";
import "./gear.css";

/** 설정 › 장비 동기화 (SyncSettings canvas). Every change is saved at once. */
export function GearSyncSettings() {
  const [state, setState] = useState<GearState | null>(null);
  const [error, setError] = useState<string | null>(null);

  const load = () => void gearApi.getGear().then(setState, (e) => setError(errorText(e)));
  useEffect(load, []);
  // A switch, or a file confirmed on a character card, changes what is saved: the form shows it before the next change
  // (both send gear-changed with the gear in place).
  useEvent<GearState>(GEAR_CHANGED, setState);

  if (!state) return error ? <p className="message error">{error}</p> : null;
  const s = state.settings;

  const save = async (next: GearSettings) => {
    setState({ ...state, settings: next });
    try {
      setState(await gearApi.saveSettings(state.id, next));
      setError(null);
    } catch (e) {
      setError(errorText(e));
      // Refused for a character no longer in place, or not saved: show what is saved.
      load();
    }
  };
  const pick = async () => {
    try {
      const path = await gearApi.pickFile();
      if (path) await save({ ...s, method: "file", watchPath: path });
    } catch (e) {
      setError(errorText(e));
    }
  };
  const isFile = s.method === "file";
  const whens = [
    {
      key: "watchAuto" as const,
      label: tx("gear.settings.watchAutoLabel"),
      note: tx("gear.settings.watchAutoNote"),
      off: !isFile,
    },
    { key: "nudgeLevel" as const, label: tx("gear.settings.nudgeLevelLabel"), note: tx("gear.settings.nudgeLevelNote"), off: false },
    {
      key: "nudgeTown" as const,
      label: tx("gear.settings.nudgeTownLabel"),
      note: tx("gear.settings.nudgeTownNote"),
      off: false,
    },
  ];

  return (
    <section className="gr-settings" aria-labelledby="gear-sync-title">
      <div className="gr-settings-main">
        <div>
          <h2 id="gear-sync-title" className="gr-settings-title">
            {tx("gear.settings.heading")}
          </h2>
          <p className="muted">{tx("gear.settings.subtitle")}</p>
        </div>

        <fieldset className="gr-fieldset">
          <legend>{tx("gear.settings.methodLegend")}</legend>
          {methodOptions().map((m) => (
            <label key={m.id} className={`panel gr-option ${s.method === m.id ? "on" : ""} ${m.off ? "off" : ""}`}>
              <input
                type="radio"
                name="gear-method"
                checked={s.method === m.id}
                disabled={m.off}
                onChange={() => !m.off && void save({ ...s, method: m.id as SyncSource })}
              />
              <span className="gr-option-text">
                <span className="gr-option-title">
                  {m.title} <span className={m.off ? "muted" : "gr-ok"}>{m.state}</span>
                </span>
                <span className="muted">{m.text}</span>
              </span>
            </label>
          ))}
          {isFile && (
            <div className="gr-file">
              <label htmlFor="gear-xml" className="muted">
                {tx("gear.settings.watchFileLabel")}
              </label>
              <input id="gear-xml" type="text" readOnly value={s.watchPath ?? ""} placeholder={tx("gear.settings.watchFilePlaceholder")} />
              <button type="button" onClick={() => void pick()}>
                {tx("gear.settings.pickFileButton")}
              </button>
            </div>
          )}
        </fieldset>

        <fieldset className="gr-fieldset">
          <legend>{tx("gear.settings.whenLegend")}</legend>
          {whens.map((w) => (
            <Choice key={w.key} label={w.label} note={w.note} checked={!w.off && s[w.key]} disabled={w.off}
              onChange={() => void save({ ...s, [w.key]: !s[w.key] })} />
          ))}
          <Choice label={tx("gear.settings.autoTenMinLabel")} note={tx("gear.settings.autoTenMinNote")} checked={false} disabled />
        </fieldset>

        <fieldset className="gr-fieldset">
          <legend>{tx("gear.settings.afterLegend")}</legend>
          <Choice radio="gear-after" label={tx("gear.settings.afterAppLabel")} note={tx("gear.settings.afterAppNote")}
            checked={s.after === "app"} onChange={() => void save({ ...s, after: "app" })} />
          <Choice radio="gear-after" label={tx("gear.settings.afterAiLabel")} note={tx("gear.settings.afterAiNote")}
            checked={s.after === "ai"} onChange={() => void save({ ...s, after: "ai" })} />
          <p className="gr-note">{tx("gear.settings.afterCacheNote")}</p>
        </fieldset>
        {error && (
          <p className="message error" role="alert">
            {error}
          </p>
        )}
      </div>

      <aside className="panel gr-settings-aside" aria-label={tx("gear.settings.summaryHeading")}>
        <h3>{tx("gear.settings.summaryHeading")}</h3>
        <ol>
          {settingsSteps(s, state.nextNudgeLevel).map((t) => (
            <li key={t}>{t}</li>
          ))}
        </ol>
        <div className="gr-out">
          <h3>{tx("gear.settings.privacyHeading")}</h3>
          <p className="muted">{tx("gear.settings.privacyAi")}</p>
          <p className="muted">{tx("gear.settings.privacyLocal")}</p>
        </div>
      </aside>
    </section>
  );
}

/** One checkbox, or one radio of the group `radio`, with its note under the label. */
function Choice({ label, note, checked, disabled = false, radio, onChange }: {
  label: string;
  note: string;
  checked: boolean;
  disabled?: boolean;
  radio?: string;
  onChange?: () => void;
}) {
  return (
    <label className={`gr-check ${disabled ? "off" : ""}`}>
      <input type={radio ? "radio" : "checkbox"} name={radio} checked={checked} disabled={disabled} onChange={onChange} />
      <span>
        {label}
        <br />
        <span className="gr-note">{note}</span>
      </span>
    </label>
  );
}
