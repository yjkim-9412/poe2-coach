import { useEffect, useState } from "react";
import { api } from "../shared/api";
import { modeLabel, ODDS_SOURCE, quickLabel } from "../shared/format";
import type { CardMode, Corner, ItemEvalMode, ProgressView, Settings } from "../shared/types";
import { AccountsPanel } from "./AccountsPanel";
import { HotkeyPanel } from "./HotkeyPanel";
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

  useEffect(() => void api.getSettings().then(setSettings), []);
  const invalidLevel = settings && (!Number.isInteger(settings.eval_level) || settings.eval_level < 1 || settings.eval_level > 100);
  const modeNow = useEvalModeNow(settings?.item_eval_mode, invalidLevel ? undefined : settings?.eval_level);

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

          <span>게임 단축키 상태</span>
          <HotkeyPanel />

          <label htmlFor="hotkey-toggle">오버레이 보이기/숨기기 키</label>
          <input id="hotkey-toggle" type="text" value={settings.hotkey_toggle} onChange={(e) => set("hotkey_toggle", e.target.value)} />

          <label htmlFor="hotkey-eval">아이템 평가 키</label>
          <input id="hotkey-eval" type="text" value={settings.hotkey_eval} onChange={(e) => set("hotkey_eval", e.target.value)} />

          <label htmlFor="hotkey-eval-detailed">1회 상세 평가 키</label>
          <div>
            <input id="hotkey-eval-detailed" type="text" value={settings.hotkey_eval_detailed}
              onChange={(e) => set("hotkey_eval_detailed", e.target.value)} />
            <p className="small muted" style={{ marginTop: 4 }}>
              빠른 평가 카드에서 누르면 화면의 아이템을 AI가 평가해요. 카드가 없으면 복사한 아이템을 평가해요.
            </p>
          </div>

          <label htmlFor="hotkey-reference">비교 기준 전환 키</label>
          <div className="column-list">
            <div className="row">
              <input id="hotkey-reference" type="text" value={settings.hotkey_reference} placeholder="미지정"
                onChange={(e) => set("hotkey_reference", e.target.value)} />
              <button type="button" onClick={() => set("hotkey_reference", "Ctrl+F2")}>Ctrl+F2 사용</button>
              {settings.hotkey_reference && <button type="button" onClick={() => set("hotkey_reference", "")}>해제</button>}
            </div>
            <p className="small muted">
              후보를 평가하면 ‘내 장비’와 먼저 비교해요. 다른 장비를 Ctrl+Alt+C로 복사하고 키를 놓은 뒤 전환 키를 누르면 이 카드에서만 비교 기준이 바뀌어요.
              다시 누르면 ‘내 장비’로 돌아와요. {settings.hotkey_eval_detailed}는 카드에 표시된 기준으로 AI에 물어봐요.
            </p>
            <p className="small muted">AI 상세 평가에는 표시된 비교 기준 장비의 옵션도 함께 전송돼요. 빠른 평가는 PC에서만 계산해요.</p>
          </div>

          <label htmlFor="hotkey-guide">육성 가이드 열기/닫기</label>
          <div className="column-list">
            <div className="row">
              <input id="hotkey-guide" type="text" value={settings.hotkey_guide} placeholder="미지정"
                onChange={(e) => set("hotkey_guide", e.target.value)} />
              <button type="button" onClick={() => set("hotkey_guide", "Ctrl+F3")}>Ctrl+F3 사용</button>
              {settings.hotkey_guide && <button type="button" onClick={() => set("hotkey_guide", "")}>해제</button>}
            </div>
            <p className="small muted">키로 열면 10초, 레벨업 때는 20초간 보여 줘요. Windows 알림에서는 한 번만 알려 줘요.</p>
            <label className="check">
              <input type="checkbox" checked={settings.guide_pinned}
                disabled={!settings.hotkey_guide.trim() || settings.card_mode === "toast"}
                onChange={(e) => set("guide_pinned", e.target.checked)} />
              가이드 키를 다시 누를 때까지 유지
            </label>
            <label className="check">
              <input type="checkbox" checked={settings.guide_on_level} onChange={(e) => set("guide_on_level", e.target.checked)} />
              매 레벨업마다 젬과 패시브 목표 표시 · 오버레이 20초
            </label>
          </div>

          <label htmlFor="gem-alerts">젬 알림</label>
          <div className="column-list">
            <label className="check">
              <input type="checkbox" id="gem-alerts" checked={settings.gem_alerts} disabled={settings.card_mode === "toast"}
                onChange={(e) => set("gem_alerts", e.target.checked)} />
              목표 3레벨 전부터 도달할 때까지 자동 표시
            </label>
            <p className="small muted">매 레벨 알림을 끄면 가까운 젬 목표가 있을 때만 젬 가이드가 떠요. 보조 젬은 연결할 스킬별로 확인해요.</p>
          </div>
          <label htmlFor="hotkey-gem-next">다음 젬 선택</label>
          <input id="hotkey-gem-next" type="text" value={settings.hotkey_gem_next} placeholder="미지정"
            onChange={(e) => set("hotkey_gem_next", e.target.value)} />
          <label htmlFor="hotkey-gem-done">젬 완료 / 취소</label>
          <div className="column-list">
            <input id="hotkey-gem-done" type="text" value={settings.hotkey_gem_done} placeholder="미지정"
              onChange={(e) => set("hotkey_gem_done", e.target.value)} />
            <p className="small muted">가이드가 펼쳐져 있을 때 선택한 줄의 젬과 보조 연결을 함께 체크해요. 한 번 더 누르면 취소할 수 있어요. 빌드 가이드에서 개별 수정할 수 있어요. 게임에 입력을 보내지 않아요.</p>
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
                      <input type="number" min={1} max={100} aria-label="상세 평가를 시작할 레벨" value={settings.eval_level || ""}
                        aria-invalid={!!invalidLevel} aria-describedby={invalidLevel ? "eval-level-error" : undefined}
                        style={{ width: 64 }} onChange={(e) => set("eval_level", Number(e.target.value))} />
                      부터 상세 평가
                    </>
                  ) : (
                    label
                  )}
                </label>
              ))}
            </div>
            {invalidLevel ? (
              <p className="message error" role="alert" id="eval-level-error">상세 평가 시작 레벨에 1부터 100까지의 정수를 입력해 주세요.</p>
            ) : modeNow && (
              <p className="small" style={{ marginTop: 4 }}>
                지금 캐릭터는 <strong>{modeLabel(modeNow.detailed)}</strong>로 봐요 ({modeNow.whyKo}).
              </p>
            )}
            <div className="panel small" style={{ marginTop: 8 }}>
              <p className="head">빠른 평가</p>
              <p className="line">앱이 바로 판단해요. AI를 호출하지 않아요.</p>
              <p className="line">같은 캐릭터·빌드로 동기화하거나 직접 저장한 부위는 재시작 후에도 자동 비교해요. 이전 버전의 장비가 연결되지 않으면 한 번 동기화해 주세요.</p>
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
            <button type="button" className="primary" disabled={!!invalidLevel} onClick={() => void run(api.saveSettings(settings), "설정을 저장했어요.")}>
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

          <span style={{ alignSelf: "start", paddingTop: 6 }}>AI 계정</span>
          <AccountsPanel />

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
