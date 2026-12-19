// Puts the release checker where Tauri's bundle.externalBin looks for it (name + target triple).
import { copyFileSync, mkdirSync } from "node:fs";

const triple = "x86_64-pc-windows-msvc";
mkdirSync("src-tauri/binaries", { recursive: true });
copyFileSync("target/release/poe2-coach-cli.exe", `src-tauri/binaries/poe2-coach-cli-${triple}.exe`);
console.log("poe2-coach-cli copied for bundling");
