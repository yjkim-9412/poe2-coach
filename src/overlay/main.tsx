import { createRoot } from "react-dom/client";
import "../shared/fonts";
import "./overlay.css";
import { App } from "./App";

createRoot(document.getElementById("root")!).render(<App />);
