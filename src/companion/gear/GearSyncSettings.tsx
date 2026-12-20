import { useEffect, useState } from "react";
import { errorText } from "../../shared/api";
import { METHODS, settingsSteps, type GearSettings, type GearState, type SyncSource } from "../../shared/gear";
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
      label: "파일이 바뀌면 바로 다시 읽기",
      note: "② XML 파일 지켜보기를 고르면 쓸 수 있어요",
      off: !isFile,
    },
    { key: "nudgeLevel" as const, label: "레벨이 5 오를 때마다 다시 동기화하라고 알려 주기", note: "게임 로그의 레벨업 줄로 알아요", off: false },
    {
      key: "nudgeTown" as const,
      label: "마을이나 은신처에 들어가면 알려 주기",
      note: "장비를 바꿨을 만한 때예요 · 게임 로그의 지역 이동 줄로 알아요",
      off: false,
    },
  ];

  return (
    <section className="gr-settings" aria-labelledby="gear-sync-title">
      <div className="gr-settings-main">
        <div>
          <h2 id="gear-sync-title" className="gr-settings-title">
            장비 동기화
          </h2>
          <p className="muted">내 장비 탭이 어디서 장비를 가져올지 정해요. 게임 메모리는 읽지 않아요.</p>
        </div>

        <fieldset className="gr-fieldset">
          <legend>동기화 방법</legend>
          {METHODS.map((m) => (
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
                지켜볼 파일
              </label>
              <input id="gear-xml" type="text" readOnly value={s.watchPath ?? ""} placeholder="아직 고르지 않았어요" />
              <button type="button" onClick={() => void pick()}>
                파일 고르기
              </button>
            </div>
          )}
        </fieldset>

        <fieldset className="gr-fieldset">
          <legend>언제 다시 동기화할지</legend>
          {whens.map((w) => (
            <Choice key={w.key} label={w.label} note={w.note} checked={!w.off && s[w.key]} disabled={w.off}
              onChange={() => void save({ ...s, [w.key]: !s[w.key] })} />
          ))}
          <Choice label="10분마다 저절로 동기화" note="④ 계정 연결이 생기면 쓸 수 있어요" checked={false} disabled />
        </fieldset>

        <fieldset className="gr-fieldset">
          <legend>동기화한 뒤 리뷰</legend>
          <Choice radio="gear-after" label="바뀐 장비만 앱이 바로 판단 (추천)" note="1초 안 · AI 비용 없음 · 자세한 리뷰는 장비마다 버튼으로"
            checked={s.after === "app"} onChange={() => void save({ ...s, after: "app" })} />
          <Choice radio="gear-after" label="바뀐 장비는 AI 리뷰까지" note="바뀐 장비 수만큼 AI를 불러요"
            checked={s.after === "ai"} onChange={() => void save({ ...s, after: "ai" })} />
          <p className="gr-note">어느 쪽이든 같은 아이템은 저장된 리뷰를 다시 써서 AI를 부르지 않아요.</p>
        </fieldset>
        {error && (
          <p className="message error" role="alert">
            {error}
          </p>
        )}
      </div>

      <aside className="panel gr-settings-aside" aria-label="지금 설정으로는">
        <h3>지금 설정으로는</h3>
        <ol>
          {settingsSteps(s, state.nextNudgeLevel).map((t) => (
            <li key={t}>{t}</li>
          ))}
        </ol>
        <div className="gr-out">
          <h3>밖으로 나가는 것</h3>
          <p className="muted">AI에는 아이템 옵션, 빌드가 원하는 옵션, 저항 값만 보내요. 캐릭터 이름·계정·빌드 코드 원문은 보내지 않아요.</p>
          <p className="muted">빌드 코드와 장비 목록은 이 컴퓨터에만 저장돼요.</p>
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
