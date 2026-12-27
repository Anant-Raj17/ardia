import assert from "node:assert/strict";
import { existsSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";
import { requirePackage } from "../lib/packages.cjs";
import { PATHS, needsMac } from "./mac-keyboard-needed.mjs";

const REPO = fileURLToPath(new URL("../../", import.meta.url));
const workflow = requirePackage("yaml").parse(readFileSync(join(REPO, ".github/workflows/mac-keyboard.yml"), "utf8"));
const diff = (path, ...lines) => [`diff --git a/${path} b/${path}`, "index 1..2 100644", `--- a/${path}`, `+++ b/${path}`, ...lines].join("\n");
const WINDOW = "third_party/gpui/gpui_macos/src/window.rs";

test("only a change to keyboard or activation code takes one of GitHub's five Macs", () => {
  for (const line of ["+    window.makeKeyAndOrderFront(None);", "-    keyboard_holder::show_in_front_with_keyboard(window);"])
    assert.equal(needsMac(diff(WINDOW, line)), true, line);
  for (const line of ["+    let shadow = 4.;", "@@ -12,0 +13 @@ fn set_title(&self) {", " window.makeKeyAndOrderFront(None);"])
    assert.equal(needsMac(diff(WINDOW, line)), false, line);
  assert.equal(needsMac(diff("third_party/gpui/gpui_macos/src/window/keyboard_holder.rs", "+use objc2::rc::Retained;")), true, "the holder itself always counts");
  assert.equal(needsMac(diff("crates/ardia-ui/src/look.rs", "+// keyboard")), false, "other files never do");
  assert.equal(needsMac([diff(WINDOW, "+    let a = 1;"), diff("README.md", "+makeKeyWindow")].join("\n")), false, "a line belongs to its own file");
});

test("the workflow starts for exactly the files it looks at", () => {
  assert.deepEqual([...workflow.on.pull_request.paths].sort(), [...PATHS].sort());
  for (const path of PATHS) assert.ok(existsSync(join(REPO, path)), `${path} is gone`);
});

test("the Mac job needs a real answer from macOS and saves nothing", () => {
  const { test: mac } = workflow.jobs;
  assert.equal(mac["runs-on"], "macos-26");
  assert.match(mac.if, /needs\.plan\.outputs\.mac == 'true'/);
  assert.equal(String(mac.env.ARDIA_REQUIRE_KEYBOARD), "1");
  assert.ok(mac["timeout-minutes"] <= 20);
  const steps = JSON.stringify(mac.steps);
  for (const name of ["question_keeps_keyboard", "appkit_main_thread"]) assert.match(steps, new RegExp(`--test ${name}\\b`));
  assert.doesNotMatch(steps, /actions\/cache|secrets\./);
  assert.deepEqual(workflow.permissions, { contents: "read" });
});
