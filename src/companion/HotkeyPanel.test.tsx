import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import type { HotkeyStatus } from "../shared/api";
import { HotkeyDetails } from "./HotkeyPanel";
import { sentText } from "./common";

const initial: HotkeyStatus = {
  inFront: false, gameElevated: null, coachElevated: false, registered: [], failures: [],
  lastPress: null, lastEval: null, hidden: false,
};

describe("단축키 진단", () => {
  it("등록 전에는 입력이나 권한 차이를 추정하지 않는다", () => {
    const html = renderToStaticMarkup(<HotkeyDetails status={initial} />);
    expect(html).toContain("게임 창을 앞으로");
    expect(html).not.toContain("관리자 권한");
  });

  it("Alt+Tab 후에도 직전 등록 실패와 마지막 입력을 따로 보여 준다", () => {
    const status = {
      ...initial, gameElevated: true, registered: ["F3"], hidden: true,
      failures: ["F2 등록 실패 · busy"], lastPress: "12:34:56 · F3",
    };
    const html = renderToStaticMarkup(<HotkeyDetails status={status} />);
    for (const text of ["대기 중", "오버레이 숨김", "F2 등록 실패", "12:34:56 · F3", "관리자 권한"]) {
      expect(html).toContain(text);
    }
  });
});

it("가이드가 별도 사본일 때만 보존 안내를 붙인다", () => {
  const path = "safe.build";
  expect(sentText({ path, copy: false })).not.toContain("기존 파일");
  expect(sentText({ path, copy: true })).toContain("기존 파일을 보존");
  expect(sentText({ path, copy: true })).toContain(path);
});
