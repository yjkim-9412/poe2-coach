import { configDefaults, defineConfig } from "vitest/config";
import react from "@vitejs/plugin-react";

// Two pages: the click-through overlay over the game and the companion window.
export default defineConfig({
  plugins: [react()],
  clearScreen: false,
  server: { port: 1420, strictPort: true },
  build: {
    target: "es2022",
    rollupOptions: { input: { overlay: "overlay.html", companion: "companion.html" } },
  },
  // Worktrees under .claude/ hold copies of the tests.
  test: { exclude: [...configDefaults.exclude, ".claude/**"] },
});
