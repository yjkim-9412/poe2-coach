import type { CSSProperties } from "react";
import claude from "../assets/ai/claude.svg";
import gemini from "../assets/ai/gemini.svg";
import openai from "../assets/ai/openai.svg";
import type { Provider } from "./types";

/**
 * Each AI's mark (simple-icons, CC0) in its brand color. The marks belong to their companies and only label which AI is
 * meant. Codex wears OpenAI's mark in the text color, since OpenAI's own dark purple disappears on this background.
 */
const LOGOS: Record<Provider, { url: string; color: string }> = {
  claude: { url: claude, color: "#d97757" },
  codex: { url: openai, color: "var(--text)" },
  agy: { url: gemini, color: "#8e75b2" },
};

/** An AI's logo. `muted` greys it out for an AI that cannot be asked now. */
export function AiLogo({ provider, size = 18, muted = false }: { provider: Provider; size?: number; muted?: boolean }) {
  const { url, color } = LOGOS[provider];
  const style = { width: size, height: size, "--logo": `url("${url}")`, "--logo-color": color } as CSSProperties;
  return <span aria-hidden="true" className={muted ? "ai-logo muted" : "ai-logo"} style={style} />;
}
