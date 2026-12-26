import assert from "node:assert/strict";
import { test } from "node:test";
import { app, maskLiterals, production, read, rust } from "../lib/gpui-source.mjs";

const WAIT = /\b(?:sleep(?:_until|_under)?|timer|import_tick|history_worker)\s*\(/g;
const STOPS_SOON = {
  "bookmark_engine/off_main.rs waited": [2, "only runs when no thread could start, and tries again after 5 seconds"],
  "control_ops/challenge.rs look_with": [1, "ends at the call's deadline"],
  "control_ops/challenge.rs open": [2, "ends at the call's deadline"],
  "control_ops/devtools_inspect.rs open": [1, "ends at OPEN_TIMEOUT"],
  "control_ops/logpoints.rs held_for": [2, "ends at OPENING_WAIT, and after SCRIPTS_SETTLE"],
  "hidden_windows/reservation.rs reserve_hidden": [1, "ends at the caller's deadline"],
  "live/session.rs run_on_coordinator": [1, "ends after LOAD_MAX_TRIES"],
};
const unlisted = (found, listed) => found.filter(({ name }) => found.filter((one) => one.name === name).length > (listed[name]?.[0] ?? 0)).map(({ at }) => at);
const outdated = (found, listed) => Object.keys(listed).filter((name) => found.filter((one) => one.name === name).length < listed[name][0]);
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
const blankInside = (code) => {
  let out = "", depth = 0;
  for (const letter of code) {
    if (letter === "}") depth -= 1;
    out += depth === 0 || letter === "\n" ? letter : " ";
    if (letter === "{") depth += 1;
  }
  return out;
};
const STILL_THE_APP = /^\s*(?:\?|\.\s*(?:filter|ok_or|ok_or_else|unwrap|expect)\s*(?=\())/;
const givesTheApp = (value, whole, isHeld) => {
  const same = /^(?:Arc::clone\(\s*&?(\w+)\s*\)|(\w+)\.clone\(\))\s*$/.exec(value.trim());
  if (same) return isHeld(same[1] ?? same[2]);
  const upgrade = /\.upgrade\(\)/.exec(value);
  if (!upgrade) return false;
  const branches = /^\s*(?:match\b|if\s+let\s+Some\(\s*(\w+)\s*\))/.exec(value);
  if (branches) {
    const kept = branches[1] ? new RegExp(String.raw`\{\s*${branches[1]}\s*\}`) : /\bSome\(\s*(\w+)\s*\)\s*(?:if\b(?:(?!=>)[\s\S])*)?=>\s*(?:\{\s*)?\1\s*[,}]/;
    return kept.test(whole.slice(upgrade.index));
  }
  let rest = value.slice(upgrade.index + upgrade[0].length);
  for (let next = STILL_THE_APP.exec(rest); next; next = STILL_THE_APP.exec(rest)) {
    rest = rest.slice(next[0].length);
    if (rest.startsWith("(")) rest = rest.slice(closing(rest, 0) + 1);
  }
  return !/^\s*[.),]/.test(rest);
};
const follow = (held, code, { header = false, self = false } = {}) => {
  const seen = blankInside(code);
  const steps = /\bdrop\(\s*(\w+)\s*\)|(\b(?:if|while)\s+|&&\s*)?\blet\s+(?:(?:Some|Ok)\(\s*)?(?:mut\s+)?(\w+)\)?\s*(?::[^=;]*)?=(?!=)/g;
  const named = (name) => held.find((one) => one.name === name && !one.hidden);
  for (const step of seen.matchAll(steps)) {
    if (step[1] && named(step[1])) held.splice(held.indexOf(named(step[1])), 1);
    if (step[1] || Boolean(step[2]) !== header) continue;
    const from = step.index + step[0].length;
    const length = seen.slice(from).search(header ? /&&\s*let\b|$/ : /;/);
    if (length < 0 || step[3] === "_") continue;
    const moved = /^\s*(\w+)\s*$/.exec(seen.slice(from, from + length));
    const source = moved && named(moved[1]);
    if (source) held.splice(held.indexOf(source), 1);
    const gives = source || givesTheApp(seen.slice(from, from + length), code.slice(from, from + length), (name) => name === "self" ? self : named(name));
    const hidden = named(step[3]);
    if (hidden) hidden.hidden = true;
    if (gives) held.push({ name: step[3] });
  }
};
const ASYNC_BLOCK = /\basync(?:\s+move)?\s*(?:\|[^|]*\|\s*)?$/;
const withoutOpenBlocks = (code) => {
  const letters = [...code];
  const open = [];
  letters.forEach((letter, at) => letter === "{" ? open.push(at) : letter === "}" && open.pop());
  for (const at of open) letters[at] = ";";
  return letters.join("");
};
const codeUntilAwaited = (code, open, header) => {
  const after = code.slice(closing(code, open) + 1, closing(code, opening(code, open)));
  if (/^[^;{}]*?\.await\b/.test(blankInside(after))) return "";
  const named = /\blet\s+(?:mut\s+)?(\w+)\s*(?::[^=;]*)?=[^;]*$/.exec(header);
  const awaited = named && new RegExp(`\\b${named[1]}\\b[^;{}]*?\\.await\\b`).exec(after);
  return awaited ? withoutOpenBlocks(after.slice(0, awaited.index)) : null;
};
const heldAfter = (held, code, self) => {
  const later = held.map((one) => ({ ...one }));
  follow(later, code, { self });
  return later.map(({ name }) => ({ name, hidden: true }));
};
const lineOf = (code, at) => code.slice(0, at).split("\n").length;
const headerOf = (code, open) => {
  const before = code.slice(0, open);
  return before.slice(Math.max(before.lastIndexOf(";"), before.lastIndexOf("}"), before.lastIndexOf("{")) + 1);
};
const inAppImpl = (code, at) => {
  for (let open = opening(code, at); open >= 0; open = opening(code, open)) {
    const header = headerOf(code, open);
    if (/(?:^|\])\s*(?:unsafe\s+)?impl\b/.test(header)) return /\bimpl\s+(?:[\w:]+\s+for\s+)?AppCoordinator\b/.test(header);
  }
  return false;
};
const holders = (source) => {
  const code = maskLiterals(source);
  const found = [];
  for (const wait of code.matchAll(WAIT)) {
    if (/\bfn\s+$/.test(code.slice(0, wait.index)) || !/^\)?\s*(?:\)\s*)*\.await\b/.test(code.slice(closing(code, wait.index + wait[0].length - 1) + 1))
      && !/select\([^;]*$/.test(code.slice(Math.max(0, wait.index - 200), wait.index))) continue;
    const self = inAppImpl(code, wait.index);
    const around = [];
    for (let open = opening(code, wait.index); open >= 0; open = opening(code, open)) {
      around.unshift(open);
      if (/\bfn\s+\w+/.test(headerOf(code, open))) break;
    }
    let held = [];
    let waits = false;
    around.forEach((open, at) => {
      const header = headerOf(code, open);
      if (ASYNC_BLOCK.test(header)) {
        const body = code.slice(open, closing(code, open));
        const until = waits ? codeUntilAwaited(code, open, header) : null;
        const outside = until === null ? [] : heldAfter(held, until, self);
        held = [...outside, ...held.filter((one) => !one.hidden && new RegExp(`\\b${one.name}\\b`).test(body))];
      }
      waits ||= /\basync\b/.test(header);
      if (/\basync\s+fn\b/.test(header) && (/:\s*(?:&\s*)?(?:Arc<\s*)?AppCoordinator\b/.test(header) || self && /\(\s*(?:&\s*self\b|self\s*:)/.test(header))) held.push({ name: "its caller's app" });
      follow(held, header, { header: true, self });
      follow(held, code.slice(open + 1, around[at + 1] ?? wait.index), { self });
    });
    if (waits && held.length) {
      const fns = [...code.slice(0, wait.index).matchAll(/\bfn\s+(\w+)/g)];
      found.push({ fn: fns.at(-1)?.[1], line: lineOf(code, wait.index), held: [...new Set(held.map((one) => one.name))] });
    }
  }
  return found;
};

test("a task that waits for a timer or a history worker doesn't keep the app alive (#17542)", () => {
  const found = rust(app).flatMap((path) => holders(production(read(path))).map(({ fn, line, held }) => ({ name: `${path.slice(app.length + 1)} ${fn}`, at: `${path}:${line} holds ${held.join(", ")}` })));
  assert.deepEqual(unlisted(found, STOPS_SOON), [], "keep a Weak and upgrade it again after the wait: the app may own this task, and then neither ever goes away");
  assert.deepEqual(outdated(found, STOPS_SOON), [], "lower the count, or remove what no longer waits like this");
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
  assert.equal(held(task("let me = me.upgrade().unwrap();\nsleep(WAIT).await;")), 1);
  assert.equal(held(task("let me = match me.upgrade() { Some(me) => me, None => return };\nsleep(WAIT).await;")), 1);
  assert.equal(held(task("let ready = match me.upgrade() { Some(me) => me.ready(), None => return };\nsleep(WAIT).await;")), 0);
  assert.equal(held(task("let ready = me.upgrade().map(|me| me.ready());\nsleep(WAIT).await;")), 0);
  assert.equal(held(task("let Some(me) = me.upgrade() else { return };\nlet other = me.clone();\ndrop(me);\nsleep(WAIT).await;")), 1);
  assert.equal(held("impl AppCoordinator {\n fn go(self: &Arc<Self>) {\n  let me = self.clone();\n  self.spawn(async move { sleep(WAIT).await; me.look(); });\n }\n}"), 1);
  assert.equal(held("impl AppCoordinator {\n async fn go(&self, ready: impl Fn() -> bool) {\n  loop { sleep(WAIT).await; }\n }\n}"), 1);
  assert.equal(held("impl Search {\n fn go(&self) {\n  let me = self.clone();\n  spawn(async move { sleep(WAIT).await; me.look(); });\n }\n}"), 0);
  assert.equal(held("impl AppCoordinator {\n fn go(&self, weak: Weak<Self>) {\n  if let Some(me) = weak.upgrade() {\n   self.spawn(async move { sleep(WAIT).await; me.look(); });\n  }\n }\n}"), 1);
  assert.equal(held("impl AppCoordinator {\n fn go(&self, weak: Weak<Self>) {\n  if let Some(me) = weak.upgrade() {\n   me.look();\n   self.spawn(async move { sleep(WAIT).await; });\n  }\n }\n}"), 0);
  assert.equal(held(task("let me = me.upgrade().unwrap().weak();\nsleep(WAIT).await;")), 0);
  assert.equal(held(task("let me = me.upgrade()?.weak();\nsleep(WAIT).await;")), 0);
  assert.equal(held(task("let ready = me.upgrade().filter(|me| me.ready()).is_some();\nsleep(WAIT).await;")), 0);
  assert.equal(held(task("let me = match me.upgrade() { Some(me) => { me } None => return };\nsleep(WAIT).await;")), 1);
  assert.equal(held(task("let me = if let Some(me) = me.upgrade() { me } else { return };\nsleep(WAIT).await;")), 1);
  assert.equal(held(task("let ready = if let Some(me) = me.upgrade() { me.ready() } else { return };\nsleep(WAIT).await;")), 0);
  assert.equal(held(task("let Some(me) = me.upgrade() else { sleep(WAIT).await; return };")), 0);
  assert.equal(held(task("let Some(app) = me.upgrade() else { return };\nlet app = app.weak();\nsleep(WAIT).await;")), 1);
  assert.equal(held(task("let Some(app) = me.upgrade() else { return };\nlet ready = async { sleep(WAIT).await; }.await;")), 1);
  assert.equal(held(task("let Some(app) = me.upgrade() else { return };\nloop {\nlet other = app.clone();\ndrop(app);\nsleep(WAIT).await;\n}")), 1);
  const cloned = (after, used) => `impl AppCoordinator {\n fn go(&self, weak: Weak<Self>) {\n  if let Some(me) = weak.upgrade() {\n   let other = me.clone();\n   ${after}\n   self.spawn(async move { sleep(WAIT).await; ${used}.look(); });\n  }\n }\n}`;
  assert.equal(held(cloned("", "other")), 1);
  assert.equal(held(cloned("let other = other.weak();", "other")), 0);
  assert.equal(held(cloned("", "nothing")), 0);
  assert.equal(held("impl AppCoordinator {\n fn go(&self, weak: Weak<Self>) {\n  if let Some(app) = weak.upgrade() {\n   let app = app;\n   self.spawn(async move { sleep(WAIT).await; app.look(); });\n  }\n }\n}"), 1);
  assert.equal(held(task("let Some(app) = me.upgrade() else { return };\nlet other = app;\ndrop(other);\nsleep(WAIT).await;")), 0);
  assert.equal(held(task("let ready = true;\nlet ready = ready;\nsleep(WAIT).await;")), 0);
  for (const guard of ["me.state() == READY", "me.count() >= 2", "me.state() != READY"]) assert.equal(held(task(`let me = match me.upgrade() { Some(me) if ${guard} => { me } _ => return };\nsleep(WAIT).await;`)), 1);
  assert.equal(held(task("let ready = match me.upgrade() { Some(me) if me.count() == 2 => me.ready(), _ => return };\nsleep(WAIT).await;")), 0);
  const inner = (block) => held(task(`let Some(app) = me.upgrade() else { return };\nlet app = app.weak();\n${block}`));
  assert.equal(inner("async move { sleep(WAIT).await; app.upgrade(); }.await;"), 1);
  assert.equal(inner("select(Box::pin(async move { sleep(WAIT).await; app.upgrade(); }), other).await;"), 1);
  assert.equal(inner("let later = async move { sleep(WAIT).await; app.upgrade(); };\nlater.await;"), 1);
  assert.equal(inner("let later = async move { sleep(WAIT).await; app.upgrade(); };\nspawn(later);"), 0);
  assert.equal(inner("let later = async move { sleep(WAIT).await; app.upgrade(); };\nif ready { look(); }\nlater.await;"), 1);
  assert.equal(inner("if ready {\nlet later = async move { sleep(WAIT).await; app.upgrade(); };\nspawn(later);\n}\nlater.await;"), 0);
  assert.equal(inner("let later = async move { sleep(WAIT).await; app.upgrade(); };\nif ready { later.await; }\nlook();"), 1);
  const dropped = (block) => held(task(`let Some(app) = me.upgrade() else { return };\nlet weak = app.weak();\nlet later = async move { sleep(WAIT).await; weak.upgrade(); };\n${block}`));
  assert.equal(dropped("drop(app);\nlater.await;"), 0);
  assert.equal(dropped("if ready { drop(app); later.await; }"), 0);
  assert.equal(dropped("later.await;\ndrop(app);"), 1);
  assert.equal(dropped("let other = app;\nlater.await;"), 1);
  assert.equal(dropped("let other = app.clone();\ndrop(app);\nlater.await;"), 1);
  assert.equal(held(task("let Some(app) = me.upgrade() else { return };\nlet later = async move { sleep(WAIT).await; app.look(); };\nlater.await;")), 1);
  assert.equal(held(task("let Some(app) = me.upgrade() else { return };\nlet _ = app;\nsleep(WAIT).await;")), 1);
  assert.equal(held("impl AppCoordinator {\n fn go(&self, weak: Weak<Self>) {\n  if let Some(app) = weak.upgrade() {\n   let _ = app;\n   self.spawn(async move { sleep(WAIT).await; app.look(); });\n  }\n }\n}"), 1);
  assert.equal(inner("spawn(async move { sleep(WAIT).await; app.upgrade(); });"), 0);
  assert.equal(held(task("let Some(app) = me.upgrade() else { return };\napp.spawn(async { sleep(WAIT).await; });")), 0);
  assert.equal(held(task("let Some(app) = me.upgrade() else { return };\napp.spawn(async { sleep(WAIT).await; app.look(); });")), 1);
});

test("a listed place can't gain another wait, and the list only shrinks", () => {
  const found = [{ name: "a.rs one", at: "a.rs:1" }, { name: "a.rs one", at: "a.rs:2" }];
  assert.deepEqual(unlisted(found, { "a.rs one": [2] }), []);
  assert.deepEqual(unlisted(found, { "a.rs one": [1] }), ["a.rs:1", "a.rs:2"]);
  assert.deepEqual(unlisted(found, {}), ["a.rs:1", "a.rs:2"]);
  assert.deepEqual(outdated(found, { "a.rs one": [3], "b.rs two": [1] }), ["a.rs one", "b.rs two"]);
});
