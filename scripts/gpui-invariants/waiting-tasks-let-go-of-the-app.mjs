import assert from "node:assert/strict";
import { test } from "node:test";
import { app, maskLiterals, production, read, rust } from "../lib/gpui-source.mjs";

const WAIT = /\b(?:sleep(?:_until|_under)?|timer|import_tick|history_worker)\s*\(/g;
const STOPS_SOON = {
  "bookmark_engine/off_main.rs waited": "only runs when no thread could start, and tries again after 5 seconds",
  "control_ops/challenge.rs look_with": "ends at the call's deadline",
  "control_ops/challenge.rs open": "ends at the call's deadline",
  "control_ops/devtools_inspect.rs open": "ends at OPEN_TIMEOUT",
  "control_ops/logpoints.rs held_for": "ends at OPENING_WAIT",
  "hidden_windows/reservation.rs reserve_hidden": "ends at the caller's deadline",
  "live/session.rs run_on_coordinator": "ends after LOAD_MAX_TRIES",
};
const closing = (code, open) => {
  for (let at = open, depth = 0; at < code.length; at += 1) {
    if ("([{".includes(code[at])) depth += 1;
    else if (")]}".includes(code[at]) && (depth -= 1) === 0) return at;
  }
  return code.length;
};
const opening = (code, from) => {
  for (let at = from - 1, depth = 0; at >= 0; at -= 1) {
    if (code[at] === "}") depth += 1;
    else if (code[at] === "{" && (depth -= 1) < 0) return at;
  }
  return -1;
};
const flat = (code) => {
  let out = "", depth = 0;
  for (const letter of code) {
    if (letter === "}") depth -= 1;
    if (depth === 0) out += letter;
    if (letter === "{") depth += 1;
  }
  return out;
};
const strong = /(\b(?:if|while)\s+|&&\s*)?\blet\s+(?:Some\(\s*)?(?:mut\s+)?(\w+)\)?\s*(?::[^=;]*)?=\s*(?:(?:(?!\bmatch\b)[^;{}])*?\.upgrade\(\)(?!\s*\.(?!filter\b|ok_or))|Arc::clone\(\s*&?self\s*\)\s*;)/g;
const kept = (code, until) => [...code.matchAll(strong)].filter((found) => until !== undefined || !found[1])
  .map((found) => ({ name: found[2], rest: code.slice(found.index) + (until ?? "") }))
  .filter(({ name, rest }) => !new RegExp(`\\bdrop\\(\\s*${name}\\s*\\)`).test(rest)).map(({ name }) => name);
const lineOf = (code, at) => code.slice(0, at).split("\n").length;
const holders = (source) => {
  const code = maskLiterals(source);
  const found = [];
  for (const wait of code.matchAll(WAIT)) {
    if (/\bfn\s+$/.test(code.slice(0, wait.index)) || !/^\)?\s*(?:\)\s*)*\.await\b/.test(code.slice(closing(code, wait.index + wait[0].length - 1) + 1))
      && !/select\([^;]*$/.test(code.slice(Math.max(0, wait.index - 200), wait.index))) continue;
    let from = wait.index;
    for (let open = opening(code, from); open >= 0; from = open, open = opening(code, from)) {
      const before = code.slice(0, open);
      const start = Math.max(before.lastIndexOf(";"), before.lastIndexOf("}"), before.lastIndexOf("{")) + 1;
      const header = before.slice(start);
      const held = [...kept(flat(code.slice(open + 1, from))), ...kept(header, flat(code.slice(open + 1, from)))];
      const named = /\basync\s+fn\s+(\w+)/.exec(header);
      const isApp = /\bimpl\s+(?:[\w:]+\s+for\s+)?AppCoordinator\b[^{}]*$/.test(code.slice(0, Math.max(0, opening(code, start))));
      if (named && (/:\s*(?:&\s*)?(?:Arc<\s*)?AppCoordinator\b/.test(header) || isApp && /\(\s*(?:&\s*self\b|self\s*:)/.test(header))) held.push("its caller's app");
      if (/\basync\s+move\s*$/.test(header)) {
        const outer = kept(flat(code.slice(opening(code, start) + 1, start)));
        const body = code.slice(open, closing(code, open));
        held.push(...outer.filter((name) => new RegExp(`\\b${name}\\b`).test(body)));
      }
      if (held.length) {
        const fns = [...code.slice(0, wait.index).matchAll(/\bfn\s+(\w+)/g)];
        found.push({ fn: fns.at(-1)?.[1], line: lineOf(code, wait.index), held });
        break;
      }
      if (named || /\basync\s+(?:move\s*)?$/.test(header) || /\bfn\s+\w+/.test(header)) break;
    }
  }
  return found;
};

test("a task that waits for a timer or a history worker doesn't keep the app alive (#17542)", () => {
  const found = rust(app).flatMap((path) => holders(production(read(path))).map(({ fn, line, held }) => ({ name: `${path.slice(app.length + 1)} ${fn}`, at: `${path}:${line} holds ${held.join(", ")}` })));
  assert.deepEqual(found.filter(({ name }) => !STOPS_SOON[name]).map(({ at }) => at), [], "keep a Weak and upgrade it again after the wait: the app may own this task, and then neither ever goes away");
  assert.deepEqual(Object.keys(STOPS_SOON).filter((name) => !found.some((one) => one.name === name)), [], "remove what no longer waits like this");
});

test("the rule finds each way a waiting task held the app", () => {
  const held = (code) => holders(code).length;
  const task = (body) => `impl AppCoordinator {\n fn go(&self) {\n  let me = self.weak();\n  self.spawn(async move {\n${body}\n  });\n }\n}`;
  assert.equal(held(task("let Some(me) = me.upgrade() else { return };\nsleep(WAIT).await;")), 1);
  assert.equal(held(task("while let Some(me) = me.upgrade() {\nme.look();\nsleep(WAIT).await;\n}")), 1);
  assert.equal(held(task("while let Some(me) = me.upgrade() {\ndrop(me);\nsleep(WAIT).await;\n}")), 0);
  assert.equal(held(task("if let Some(me) = me.upgrade() { me.look(); }\nsleep(WAIT).await;")), 0);
  assert.equal(held(task("sleep(WAIT).await;\nlet Some(me) = me.upgrade() else { return };\nme.look();")), 0);
  assert.equal(held("impl AppCoordinator {\n fn go(self: &Arc<Self>) {\n  let me = Arc::clone(self);\n  self.spawn(async move { loop { me.look(); sleep(WAIT).await; } });\n }\n}"), 1);
  assert.equal(held("impl AppCoordinator {\n async fn follow(self: &Arc<Self>) {\n  loop { sleep(WAIT).await; }\n }\n}"), 1);
  assert.equal(held("impl Load {\n async fn apply(&self, app: &AppCoordinator) {\n  history_worker(app, move || prepare()).await;\n }\n}"), 1);
  assert.equal(held("impl Load {\n async fn apply(&self, app: &Weak<AppCoordinator>) {\n  history_worker(app, move || prepare()).await;\n }\n}"), 0);
});
