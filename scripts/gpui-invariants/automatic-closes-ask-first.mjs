import assert from "node:assert/strict";
import { test } from "node:test";
import { app, functionBody, production, read, rust, rustFns } from "../lib/gpui-source.mjs";

const CLOSE = /\.(?:close_unless_in_use|close_group_unless_in_use)\(/;
const ASK = /\.(?:without_unsaved_work|group_holds_nothing)\(/;
const unasked = (code) => rustFns(code)
  .filter(({ body }) => CLOSE.test(body) && !(body.search(ASK) >= 0 && body.search(ASK) < body.search(CLOSE)))
  .map(({ name }) => name);

test("a tab nobody closed is asked about unsaved work before Ardia closes it (#18235)", () => {
  const sources = rust(app)
    .filter((path) => !/(?:^|[/_])tests?(?:\.rs|\/)/.test(path))
    .map((path) => ({ path, code: production(read(path)) }));
  const closing = sources.filter(({ code }) => CLOSE.test(code));
  assert.ok(closing.length >= 2, "the automatic closes moved: point this check at them");
  assert.deepEqual(closing.flatMap(({ path, code }) => unasked(code).map((name) => `${path} ${name}`)), [],
    "pass the tabs through LiveHub::without_unsaved_work or AppCoordinator::without_unsaved_work first");
  assert.match(functionBody(production(read(`${app}/calendar/meeting_groups.rs`)), "group_holds_nothing"), /\.without_unsaved_work\(/);
  assert.match(functionBody(production(read(`${app}/live/mod.rs`)), "start_live"), /\.ask_before_closing\(self\.weak\(\)\)[\s\S]*hub\.start\(\)/);
});

test("the check sees a close that doesn't ask, or asks too late", () => {
  const body = (lines) => `impl A {\n    fn sweep(&self) {\n        ${lines}\n    }\n}\n`;
  assert.deepEqual(unasked(body("store.close_unless_in_use(&tabs);")), ["sweep"]);
  assert.deepEqual(unasked(body("store.close_unless_in_use(&tabs); hub.without_unsaved_work(tabs);")), ["sweep"]);
  assert.deepEqual(unasked(body("let tabs = hub.without_unsaved_work(tabs); store.close_unless_in_use(&tabs);")), []);
});
