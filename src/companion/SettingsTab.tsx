import type { LanguageControl } from "./LanguageSwitcher";
import { tx } from "../shared/i18n";
import { useEffect, useState } from "react";
import { api } from "../shared/api";
import { modeLabel, oddsSource, quickLabel } from "../shared/format";
import type { CardMode, Corner, ItemEvalMode, ProgressView, Settings } from "../shared/types";
import { AccountsPanel } from "./AccountsPanel";
import { CharactersSettings } from "./CharactersSettings";
import { HotkeyPanel } from "./HotkeyPanel";
import { statusOf, StatusLine, useEvalModeNow, type Status } from "./common";
import { GearSyncSettings } from "./gear/GearSyncSettings";

const cornerOptions = (): [Corner, string][] => [
  ["top_right", tx("settings.corners.top_right")],
  ["middle_right", tx("settings.corners.middle_right")],
  ["top_left", tx("settings.corners.top_left")],
];

const cardModes = (): [CardMode, string][] => [
  ["overlay", tx("settings.cardModes.overlay")],
  ["toast", tx("settings.cardModes.toast")],
];

/** "level" has the level box in its label. */
const evalModes = (): [ItemEvalMode, string][] => [
  ["auto", tx("settings.evalModes.auto")],
  ["level", ""],
  ["short", tx("settings.evalModes.short")],
  ["detailed", tx("settings.evalModes.detailed")],
];

export function SettingsTab({ progress, control }: { control: LanguageControl; progress: ProgressView | null }) {
  const [settings, setSettings] = useState<Settings | null>(null);
  const [level, setLevel] = useState("");
  const [message, setMessage] = useState<Status | null>(null);

  useEffect(() => void api.getSettings().then(setSettings), []);
  useEffect(() => setMessage(null), [control.language]);
  const invalidLevel = settings && (!Number.isInteger(settings.eval_level) || settings.eval_level < 1 || settings.eval_level > 100);
  const modeNow = useEvalModeNow(settings?.item_eval_mode, invalidLevel ? undefined : settings?.eval_level);

  if (!settings) return null;
  const set = <K extends keyof Settings>(key: K, value: Settings[K]) => setSettings({ ...settings, [key]: value });
  const run = async (action: Promise<void>, ok: string) => setMessage(await statusOf(action.then(() => ok)));

  return (
    <>
      <section className="section">
        <h2>{tx("settings.heading")}</h2>
        <div className="form">
          <label htmlFor="language">{tx("settings.languageLabel")}</label>
          <div className="column-list">
            <select id="language" value={control.language} disabled={control.busy}
              onChange={(e) => control.onChange(e.target.value as Settings["language"])}>
              <option value="ko" lang={control.language}>{tx("settings.languages.ko")}</option>
              <option value="en" lang="en">{tx("settings.languages.en")}</option>
            </select>
            <p className="small muted">{tx("settings.languageNote")}</p>
          </div>
          <label htmlFor="log-path">{tx("settings.logPathLabel")}</label>
          <div>
            <input id="log-path" type="text" style={{ width: "100%" }} value={settings.log_path}
              onChange={(e) => set("log_path", e.target.value)} />
            <p className="small muted" style={{ marginTop: 4 }}>
              {progress?.logPath ? tx("settings.logReading") : tx("settings.logMissing")}
            </p>
          </div>

          <span>{tx("settings.hotkeyStatusLabel")}</span>
          <HotkeyPanel />

          <p className="small muted" style={{ gridColumn: "1 / -1", margin: 0 }}>
            {tx("settings.defaultLayoutNote")}
          </p>

          <label htmlFor="hotkey-toggle">{tx("settings.hotkeyToggleLabel")}</label>
          <div className="column-list">
            <input id="hotkey-toggle" type="text" value={settings.hotkey_toggle} onChange={(e) => set("hotkey_toggle", e.target.value)} />
            <p className="small muted">{tx("settings.hotkeyToggleNote")}</p>
          </div>

          <label htmlFor="hotkey-eval">{tx("settings.hotkeyEvalLabel")}</label>
          <input id="hotkey-eval" type="text" value={settings.hotkey_eval} onChange={(e) => set("hotkey_eval", e.target.value)} />

          <label htmlFor="hotkey-eval-detailed">{tx("settings.hotkeyEvalDetailedLabel")}</label>
          <div>
            <input id="hotkey-eval-detailed" type="text" value={settings.hotkey_eval_detailed}
              onChange={(e) => set("hotkey_eval_detailed", e.target.value)} />
            <p className="small muted" style={{ marginTop: 4 }}>
              {tx("settings.hotkeyEvalDetailedNote")}
            </p>
          </div>

          <label htmlFor="hotkey-reference">{tx("settings.hotkeyReferenceLabel")}</label>
          <div className="column-list">
            <div className="row">
              <input id="hotkey-reference" type="text" value={settings.hotkey_reference} placeholder={tx("settings.unassignedPlaceholder")}
                onChange={(e) => set("hotkey_reference", e.target.value)} />
              <button type="button" onClick={() => set("hotkey_reference", "Ctrl+F2")}>{tx("settings.useKeyButton", { key: "Ctrl+F2" })}</button>
              {settings.hotkey_reference && <button type="button" onClick={() => set("hotkey_reference", "")}>{tx("app.clear")}</button>}
            </div>
            <p className="small muted">
              {tx("settings.hotkeyReferenceNote1", { detailedKey: settings.hotkey_eval_detailed })}

            </p>
            <p className="small muted">{tx("settings.hotkeyReferenceNote2")}</p>
          </div>

          <label htmlFor="hotkey-guide">{tx("settings.hotkeyGuideLabel")}</label>
          <div className="column-list">
            <div className="row">
              <input id="hotkey-guide" type="text" value={settings.hotkey_guide} placeholder={tx("settings.unassignedPlaceholder")}
                onChange={(e) => set("hotkey_guide", e.target.value)} />
              <button type="button" onClick={() => set("hotkey_guide", "F3")}>{tx("settings.useKeyButton", { key: "F3" })}</button>
              {settings.hotkey_guide && <button type="button" onClick={() => set("hotkey_guide", "")}>{tx("app.clear")}</button>}
            </div>
            <p className="small muted">{tx("settings.hotkeyGuideNote")}</p>
            <label className="check">
              <input type="checkbox" checked={settings.guide_pinned}
                disabled={!settings.hotkey_guide.trim() || settings.card_mode === "toast"}
                onChange={(e) => set("guide_pinned", e.target.checked)} />
              {tx("settings.guidePinnedLabel")}
            </label>
            <label className="check">
              <input type="checkbox" checked={settings.guide_on_level} onChange={(e) => set("guide_on_level", e.target.checked)} />
              {tx("settings.guideOnLevelLabel")}
            </label>
          </div>

          <label htmlFor="gem-alerts">{tx("settings.gemAlertsLabel")}</label>
          <div className="column-list">
            <label className="check">
              <input type="checkbox" id="gem-alerts" checked={settings.gem_alerts} disabled={settings.card_mode === "toast"}
                onChange={(e) => set("gem_alerts", e.target.checked)} />
              {tx("settings.gemAlertsCheckbox")}
            </label>
            <p className="small muted">{tx("settings.gemAlertsNote")}</p>
          </div>
          <label htmlFor="hotkey-gem-next">{tx("settings.hotkeyGemNextLabel")}</label>
          <input id="hotkey-gem-next" type="text" value={settings.hotkey_gem_next} placeholder={tx("settings.unassignedPlaceholder")}
            onChange={(e) => set("hotkey_gem_next", e.target.value)} />
          <label htmlFor="hotkey-gem-done">{tx("settings.hotkeyGemDoneLabel")}</label>
          <div className="column-list">
            <input id="hotkey-gem-done" type="text" value={settings.hotkey_gem_done} placeholder={tx("settings.unassignedPlaceholder")}
              onChange={(e) => set("hotkey_gem_done", e.target.value)} />
            <p className="small muted">{tx("settings.hotkeyGemDoneNote")}</p>
          </div>

          <span id="eval-mode" style={{ alignSelf: "start", paddingTop: 2 }}>{tx("settings.evalModeLabel")}</span>
          <div>
            <div role="radiogroup" aria-labelledby="eval-mode" className="column-list">
              {evalModes().map(([v, label]) => (
                <label key={v} className="check">
                  <input type="radio" name="eval-mode" checked={settings.item_eval_mode === v} onChange={() => set("item_eval_mode", v)} />
                  {v === "level" ? (
                    <>
                      {tx("settings.evalModes.levelPrefix")}
                      <input type="number" min={1} max={100} aria-label={tx("settings.evalModes.levelInputAria")} value={settings.eval_level || ""}
                        aria-invalid={!!invalidLevel} aria-describedby={invalidLevel ? "eval-level-error" : undefined}
                        style={{ width: 64 }} onChange={(e) => set("eval_level", Number(e.target.value))} />
                      {tx("settings.evalModes.levelSuffix")}
                    </>
                  ) : (
                    label
                  )}
                </label>
              ))}
            </div>
            {invalidLevel ? (
              <p className="message error" role="alert" id="eval-level-error">{tx("settings.evalLevelError")}</p>
            ) : modeNow && (
              <p className="small" style={{ marginTop: 4 }}>
                {tx("settings.evalModeNow", { mode: modeLabel(modeNow.detailed), why: modeNow.whyKo })}
              </p>
            )}
            <div className="panel small" style={{ marginTop: 8 }}>
              <p className="head">{tx("settings.quickBoxTitle")}</p>
              <p className="line">{tx("settings.quickBoxLine1")}</p>
              <p className="line">{tx("settings.quickBoxLine2")}</p>
              <p className="line">{tx("settings.quickBoxLine3", { fit: quickLabel("fit"), poor: quickLabel("poor") })}</p>
              <p className="head" style={{ marginTop: 6 }}>{tx("settings.detailedBoxTitle")}</p>
              <p className="line">{tx("settings.detailedBoxLine1")}</p>
              <p className="line">{tx("settings.detailedBoxLine2")}</p>
            </div>
            <p className="small muted" style={{ marginTop: 6 }}>
              {tx("settings.oddsCreditNote", { source: oddsSource() })}

            </p>
          </div>

          <label htmlFor="corner">{tx("settings.cornerLabel")}</label>
          <select id="corner" value={settings.corner} onChange={(e) => set("corner", e.target.value as Corner)}>
            {cornerOptions().map(([v, label]) => (
              <option key={v} value={v}>{label}</option>
            ))}
          </select>

          <span id="card-mode">{tx("settings.cardModeLabel")}</span>
          <div role="radiogroup" aria-labelledby="card-mode" className="row">
            {cardModes().map(([v, label]) => (
              <label key={v} className="check">
                <input type="radio" name="card-mode" checked={settings.card_mode === v} onChange={() => set("card_mode", v)} />
                {label}
              </label>
            ))}
          </div>

          <span />
          <div>
            <button type="button" className="primary" disabled={!!invalidLevel} onClick={() => void run(api.saveSettings({ ...settings, language: control.language }), tx("settings.savedNotice"))}>
              {tx("settings.saveButton")}
            </button>
          </div>

          <span style={{ alignSelf: "start", paddingTop: 6 }}>{tx("settings.aiAccountsLabel")}</span>
          <AccountsPanel />

          <label htmlFor="level">{tx("settings.manualLevelLabel")}</label>
          <div className="row">
            <input id="level" type="number" min={1} max={100} value={level} placeholder={String(progress?.level || "")}
              onChange={(e) => setLevel(e.target.value)} />
            <button type="button" disabled={!progress} onClick={() => progress && void run(api.setLevel(progress.id, Number(level)), tx("settings.levelSetNotice", { level }))}>
              {tx("settings.applyLevelButton")}
            </button>
          </div>
        </div>
        <StatusLine status={message} />
      </section>
      <CharactersSettings onLogChosen={(path) => setSettings((current) => current && { ...current, log_path: path })} />
      <GearSyncSettings />
    </>
  );
}
