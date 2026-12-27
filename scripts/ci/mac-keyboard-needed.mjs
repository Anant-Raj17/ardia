import { execFileSync } from "node:child_process";
import { appendFileSync } from "node:fs";
import { pathToFileURL } from "node:url";

const WHOLE = [
  ".github/workflows/mac-keyboard.yml",
  "scripts/ci/mac-keyboard-needed.mjs",
  "third_party/gpui/gpui_macos/src/window/keyboard_holder.rs",
  "third_party/gpui/gpui_macos/tests/question_keeps_keyboard.rs",
  "crates/ardia-engine/src/macos/keyboard_holder.h",
];
const KEYBOARD_LINES = [
  "third_party/gpui/gpui_macos/src/window.rs",
  "third_party/gpui/gpui_macos/Cargo.toml",
  "crates/ardia-engine/src/macos/bridge.mm",
  "crates/ardia-engine/src/macos/platform.rs",
  "crates/ardia-engine/tests/appkit_main_thread/cases.rs",
];
export const PATHS = [...WHOLE, ...KEYBOARD_LINES];
const KEYBOARD = /keyboard|makeKey|keyWindow|KeyWindow|modalWindow|orderFront|activation_is_redundant|activateIgnoringOtherApps/;

export function needsMac(diff) {
  let path = null;
  for (const line of diff.split("\n")) {
    if (line.startsWith("diff --git ")) {
      path = PATHS.find((one) => line.endsWith(` b/${one}`) || line.includes(` a/${one} `)) ?? null;
      if (WHOLE.includes(path)) return true;
    } else if (path && /^[-+]/.test(line) && !/^(?:---|\+\+\+) /.test(line) && KEYBOARD.test(line)) return true;
  }
  return false;
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? "").href) {
  const diff = execFileSync("git", ["diff", "--unified=0", "--no-ext-diff", "--no-renames", "HEAD^1", "HEAD", "--", ...PATHS], { encoding: "utf8", maxBuffer: 1 << 28 });
  const mac = needsMac(diff);
  console.log(mac ? "keyboard code changed, so a Mac checks it" : "no keyboard code changed, so no Mac is taken");
  if (process.env.GITHUB_OUTPUT) appendFileSync(process.env.GITHUB_OUTPUT, `mac=${mac}\n`);
}
