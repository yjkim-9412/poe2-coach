import { useEffect, useState } from "react";
import { api, errorText } from "../shared/api";
import type { CardMode, Corner, ProgressView, Settings, ToolStatus } from "../shared/types";

const CORNERS: [Corner, string][] = [
  ["top_right", "오른쪽 위"],
  ["middle_right", "오른쪽 가운데"],
  ["top_left", "왼쪽 위"],
];

const CARD_MODES: [CardMode, string][] = [
  ["overlay", "게임 위 카드"],
  ["toast", "Windows 알림"],
];

export function SettingsTab({ progress }: { progress: ProgressView | null }) {
  const [settings, setSettings] = useState<Settings | null>(null);
  const [level, setLevel] = useState("");
  const [message, setMessage] = useState<{ ok: boolean; text: string } | null>(null);

  const [tools, setTools] = useState<ToolStatus[] | "checking">("checking");
  const checkTools = () => {
    setTools("checking");
    api.aiStatus().then(
      (t) => setTools(t),
      () => setTools([]),
    );
  };

  useEffect(() => void api.getSettings().then(setSettings), []);
  useEffect(checkTools, []);

  if (!settings) return null;
  const set = <K extends keyof Settings>(key: K, value: Settings[K]) => setSettings({ ...settings, [key]: value });
  const run = async (action: Promise<void>, ok: string) => {
    try {
      await action;
      setMessage({ ok: true, text: ok });
    } catch (e) {
      setMessage({ ok: false, text: errorText(e) });
    }
  };

  const characters = progress?.charactersSeen ?? [];
  return (
    <section className="section">
      <h2>설정</h2>
      <div className="form">
        <label htmlFor="log-path">게임 로그 파일</label>
        <div>
          <input id="log-path" type="text" style={{ width: "100%" }} value={settings.log_path}
            onChange={(e) => set("log_path", e.target.value)} />
          <p className="small muted" style={{ marginTop: 4 }}>
            {progress?.logFound ? "로그를 읽고 있어요." : "로그를 못 찾았어요. 게임을 켜면 자동으로 찾아요."}
          </p>
        </div>

        <label htmlFor="hotkey-toggle">오버레이 숨기기 키</label>
        <input id="hotkey-toggle" type="text" value={settings.hotkey_toggle} onChange={(e) => set("hotkey_toggle", e.target.value)} />

        <label htmlFor="hotkey-eval">아이템 평가 키</label>
        <input id="hotkey-eval" type="text" value={settings.hotkey_eval} onChange={(e) => set("hotkey_eval", e.target.value)} />

        <label htmlFor="corner">카드 위치</label>
        <select id="corner" value={settings.corner} onChange={(e) => set("corner", e.target.value as Corner)}>
          {CORNERS.map(([v, label]) => (
            <option key={v} value={v}>{label}</option>
          ))}
        </select>

        <span id="card-mode">카드 방식</span>
        <div role="radiogroup" aria-labelledby="card-mode" className="row">
          {CARD_MODES.map(([v, label]) => (
            <label key={v} className="check">
              <input type="radio" name="card-mode" checked={settings.card_mode === v} onChange={() => set("card_mode", v)} />
              {label}
            </label>
          ))}
        </div>

        <span />
        <div>
          <button type="button" className="primary" onClick={() => void run(api.saveSettings(settings), "설정을 저장했어요.")}>
            설정 저장
          </button>
        </div>

        <label htmlFor="character">따라갈 캐릭터</label>
        <select id="character" value={settings.character ?? ""}
          onChange={(e) => {
            const name = e.target.value || null;
            set("character", name);
            void run(api.setCharacter(name), name ? `${name}을(를) 따라가요.` : "로그의 마지막 캐릭터를 따라가요.");
          }}>
          <option value="">로그의 마지막 캐릭터</option>
          {[...new Set([...(settings.character ? [settings.character] : []), ...characters])].map((c) => (
            <option key={c} value={c}>{c}</option>
          ))}
        </select>

        <span style={{ alignSelf: "start", paddingTop: 2 }}>AI 도구</span>
        <div>
          {tools === "checking" ? (
            <p className="message" role="status" style={{ margin: 0 }}>확인하는 중…</p>
          ) : (
            <ol className="tools" role="status">
              {tools.map((t) => (
                <li key={t.name} className={t.found ? "ok" : "muted"}>
                  {t.name} — {t.found ? "설치됨" : "없음"}
                </li>
              ))}
            </ol>
          )}
          <p className="small muted" style={{ margin: "4px 0 8px" }}>
            이 순서로 물어보고, 앞 도구가 없거나 답하지 못하면 다음 도구가 답해요. 각 도구에 로그인되어 있어야 해요.
            앱은 키를 저장하지 않아요.
          </p>
          <button type="button" onClick={checkTools} disabled={tools === "checking"}>
            다시 확인
          </button>
        </div>

        <label htmlFor="level">레벨 직접 바꾸기</label>
        <div className="row">
          <input id="level" type="number" min={1} max={100} value={level} placeholder={String(progress?.level || "")}
            onChange={(e) => setLevel(e.target.value)} />
          <button type="button" onClick={() => void run(api.setLevel(Number(level)), `레벨을 ${level}로 바꿨어요.`)}>
            바꾸기
          </button>
        </div>
      </div>
      {message && (
        <p className={`message ${message.ok ? "ok" : "error"}`} role="status">
          {message.text}
        </p>
      )}
    </section>
  );
}
