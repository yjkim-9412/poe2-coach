import { createRoot } from "react-dom/client";
import "../shared/fonts";
import "./companion.css";
import { App } from "./App";

createRoot(document.getElementById("root")!).render(<App />);
