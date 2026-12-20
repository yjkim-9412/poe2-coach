import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import type { ChatIndex } from "../shared/types";
import { ChatSessions } from "./ChatSessions";

const saved: ChatIndex = {
  active: 2, warning: null,
  sessions: [
    { id: 2, title: "두 번째 <활>", count: 3, updatedAt: 1750000000000 },
    { id: 1, title: "첫 질문", count: 1, updatedAt: 1740000000000 },
  ],
};

function html(index = saved, busy = false, confirming = false) {
  return renderToStaticMarkup(
    <ChatSessions index={index} hasTurns={index.active !== null} busy={busy} confirming={confirming}
      onConfirm={() => {}} onSelect={() => {}} onDelete={() => {}} />,
  );
}

describe("코치 대화 기록", () => {
  it("선택한 대화와 질문 개수를 보여주고 제목은 텍스트로 표시한다", () => {
    const output = html();
    expect(output).toMatch(/<option value="2" selected="">두 번째 &lt;활&gt; · 질문 3개/);
    expect(output).toContain("첫 질문");
    expect(output).not.toContain("대화 삭제 확인");
  });

  it("새 대화에서도 기록을 열 수 있고 빈 대화는 삭제할 수 없다", () => {
    const output = html({ ...saved, active: null });
    expect(output).not.toMatch(/<select[^>]+disabled/);
    expect(output).toContain("첫 질문");
    expect(output).toMatch(/<button[^>]+disabled[^>]*>삭제/);
  });

  it("스트리밍 중에는 전환과 삭제를 잠그고 삭제하려면 별도 확인을 받는다", () => {
    const output = html(saved, true);
    expect(output).toMatch(/<select[^>]+disabled/);
    expect(output.match(/<button[^>]+disabled/g)).toHaveLength(2);
    const confirm = html(saved, false, true);
    expect(confirm).toContain("취소");
    expect(confirm).toContain("대화 삭제");
    expect(confirm).toMatch(/<select[^>]+disabled/);
  });

  it("저장 실패 안내와 대화 목록을 함께 표시한다", () => {
    const output = html({ ...saved, warning: "대화가 저장되지 않았어요." });
    expect(output).toContain('role="alert"');
    expect(output).toContain("대화가 저장되지 않았어요.");
    expect(output).toContain("첫 질문");
  });
});
