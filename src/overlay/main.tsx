import { createRoot } from "react-dom/client";

// Task 8 shell: an empty frame that shows where cards will appear. Cards come in Task 10.
function Overlay() {
  return (
    <div
      style={{
        position: "fixed",
        inset: 0,
        border: "2px dashed rgba(212, 175, 55, 0.8)",
        borderRadius: 12,
        boxSizing: "border-box",
      }}
    />
  );
}

document.documentElement.style.background = "transparent";
document.body.style.margin = "0";
document.body.style.background = "transparent";
createRoot(document.getElementById("root")!).render(<Overlay />);
