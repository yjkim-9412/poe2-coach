import { useEffect, useState } from "react";
import { api } from "../shared/api";
import { modeLabel, ODDS_SOURCE, quickLabel } from "../shared/format";
import type { CardMode, Corner, ItemEvalMode, ProgressView, Settings, ToolStatus } from "../shared/types";
import { statusOf, StatusLine, useEvalModeNow, type Status } from "./common";
import { GearSyncSettings } from "./gear/GearSyncSettings";

const CORNERS: [Corner, string][] = [
  ["top_right", "오른쪽 위"],
  ["middle_right", "오른쪽 가운데"],
  ["top_left", "왼쪽 위"],
];

const CARD_MODES: [CardMode, string][] = [
  ["overlay", "게임 화면 오버레이"],
  ["toast", "Windows 알림"],
];

/** "level" has the level box in its label. */
const EVAL_MODES: [ItemEvalMode, string][] = [
  ["auto", "자동 (추천) — 1~3막·막간은 빠른 평가, 엔드게임(지도)부터 상세 평가"],
  ["level", ""],
  ["short", "항상 빠른 평가"],
  ["detailed", "항상 상세 평가"],
];

export function SettingsTab({ progress }: { progress: ProgressView | null }) {
  const [settings, setSettings] = useState<Settings | null>(null);
  const [level, setLevel] = useState("");
  const [message, setMessage] = useState<Status | null>(null);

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
  const modeNow = useEvalModeNow(settings?.item_eval_mode, settings?.eval_level);

  if (!settings) return null;
  const set = <K extends keyof Settings>(key: K, value: Settings[K]) => setSettings({ ...settings, [key]: value });
  const run = async (action: Promise<void>, ok: string) => setMessage(await statusOf(action.then(() => ok)));

  const characters = progress?.charactersSeen ?? [];
  return (
    <>
      <section className="section">
        <h2>설정</h2>
        <div className="form">
          <label htmlFor="log-path">게임 로그 파일</label>
          <div>
            <input id="log-path" type="text" style={{ width: "100%" }} value={settings.log_path}
              onChange={(e) => set("log_path", e.target.value)} />
            <p className="small muted" style={{ marginTop: 4 }}>
              {progress?.logPath ? "로그를 읽고 있어요." : "로그를 못 찾았어요. 게임을 켜면 자동으로 찾아요."}
            </p>
          </div>

          <label htmlFor="hotkey-toggle">오버레이 보이기/숨기기 키</label>
          <input id="hotkey-toggle" type="text" value={settings.hotkey_toggle} onChange={(e) => set("hotkey_toggle", e.target.value)} />

          <label htmlFor="hotkey-eval">아이템 평가 키</label>
          <input id="hotkey-eval" type="text" value={settings.hotkey_eval} onChange={(e) => set("hotkey_eval", e.target.value)} />

          <label htmlFor="hotkey-eval-detailed">1회 상세 평가 키</label>
          <div>
            <input id="hotkey-eval-detailed" type="text" value={settings.hotkey_eval_detailed}
              onChange={(e) => set("hotkey_eval_detailed", e.target.value)} />
            <p className="small muted" style={{ marginTop: 4 }}>빠른 평가로 볼 때도 이 키를 누르면 그 아이템만 상세 평가해요.</p>
          </div>

          <span id="eval-mode" style={{ alignSelf: "start", paddingTop: 2 }}>평가 방식</span>
          <div>
            <div role="radiogroup" aria-labelledby="eval-mode" className="column-list">
              {EVAL_MODES.map(([v, label]) => (
                <label key={v} className="check">
                  <input type="radio" name="eval-mode" checked={settings.item_eval_mode === v} onChange={() => set("item_eval_mode", v)} />
                  {v === "level" ? (
                    <>
                      레벨
                      <input type="number" min={1} max={100} aria-label="상세 평가를 시작할 레벨" value={settings.eval_level}
                        style={{ width: 64 }} onChange={(e) => set("eval_level", Number(e.target.value))} />
                      부터 상세 평가
                    </>
                  ) : (
                    label
                  )}
                </label>
              ))}
            </div>
            {modeNow && (
              <p className="small" style={{ marginTop: 4 }}>
                지금 캐릭터는 <strong>{modeLabel(modeNow.detailed)}</strong>로 봐요 ({modeNow.whyKo}).
              </p>
            )}
            <div className="panel small" style={{ marginTop: 8 }}>
              <p className="head">빠른 평가</p>
              <p className="line">앱이 바로 판단해요. AI를 호출하지 않아요.</p>
              <p className="line">{quickLabel("fit")} · {quickLabel("poor")}와 핵심 옵션 3개를 보여 줘요. 오브는 진화의 오브와 확장의 오브만 추천해요.</p>
              <p className="head" style={{ marginTop: 6 }}>상세 평가</p>
              <p className="line">앱이 등급과 오브 확률을 먼저 보여 주고, 이어서 AI가 오브 사용 여부를 판단해요. 10초 정도 걸려요.</p>
              <p className="line">좋은 옵션이 제거될 확률까지 보여 줘요.</p>
            </div>
            <p className="small muted" style={{ marginTop: 6 }}>
              확률 데이터: {ODDS_SOURCE}. 개인용으로만 써요. 앱은 게임 중에 이 데이터를
              받지 않고, 새 패치가 나오면 갱신 스크립트로 다시 받아요.
            </p>
          </div>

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

          <label htmlFor="character">추적할 캐릭터</label>
          <select id="character" value={settings.character ?? ""}
            onChange={(e) => {
              const name = e.target.value || null;
              set("character", name);
              void run(api.setCharacter(name), name ? `${name} 캐릭터를 추적해요.` : "로그의 최근 캐릭터를 자동으로 추적해요.");
            }}>
            <option value="">자동 추적 (로그의 최근 캐릭터)</option>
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
              이 순서대로 요청하며, 이전 도구가 없거나 응답하지 못하면 다음 도구로 넘어가요. 사용할 도구에 미리 로그인해 주세요.
              앱에는 별도의 API 키를 저장하지 않아요.
            </p>
            <button type="button" onClick={checkTools} disabled={tools === "checking"}>
              다시 확인
            </button>
          </div>

          <label htmlFor="level">레벨 직접 바꾸기</label>
          <div className="row">
            <input id="level" type="number" min={1} max={100} value={level} placeholder={String(progress?.level || "")}
              onChange={(e) => setLevel(e.target.value)} />
            <button type="button" onClick={() => void run(api.setLevel(Number(level)), `레벨을 ${level}레벨로 바꿨어요.`)}>
              바꾸기
            </button>
          </div>
        </div>
        <StatusLine status={message} />
      </section>
      <GearSyncSettings />
    </>
  );
}
