import { createRoot } from "react-dom/client";

// Task 8 shell. The companion window's screens come in Task 10.
function Companion() {
  return (
    <main style={{ fontFamily: "sans-serif", padding: 24 }}>
      <h1>POE2 AI 코치</h1>
      <p>게임을 켜면 오른쪽 위에 알림 틀이 보여요.</p>
    </main>
  );
}

createRoot(document.getElementById("root")!).render(<Companion />);
