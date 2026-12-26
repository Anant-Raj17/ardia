import assert from "node:assert/strict";
import { test } from "node:test";
import { appHolders } from "../lib/app-holders.mjs";
import { app, production, read, rust } from "../lib/gpui-source.mjs";

const WAITS = /\b(?:sleep(?:_until|_under)?|timer|import_tick|history_worker)\s*\(/;
const STOPS_SOON = {
  "bookmark_engine/off_main.rs waited": [2, "only runs when no thread could start, and tries again after 5 seconds"],
  "control_ops/challenge.rs look_with": [1, "ends at the call's deadline"],
  "control_ops/challenge.rs open": [2, "ends at the call's deadline"],
  "control_ops/devtools_inspect.rs open": [1, "ends at OPEN_TIMEOUT"],
  "control_ops/focus.rs focus": [1, "ends at FOCUS_CONFIRM_LIMIT"],
  "control_ops/logpoints.rs held_for": [2, "ends at OPENING_WAIT, and after SCRIPTS_SETTLE"],
  "hidden_windows/reservation.rs reserve_hidden": [1, "ends at the caller's deadline"],
  "live/session.rs run_on_coordinator": [1, "ends after LOAD_MAX_TRIES"],
  "webkit/site_sync.rs on_site_gate": [1, "ends at GATE_DEADLINE"],
};
const unlisted = (found, listed) => found.filter(({ name }) => found.filter((one) => one.name === name).length > (listed[name]?.[0] ?? 0)).map(({ at }) => at);
const outdated = (found, listed) => Object.keys(listed).filter((name) => found.filter((one) => one.name === name).length < listed[name][0]);

test("a task that waits for a timer or a history worker doesn't keep the app alive (#17542)", () => {
  const files = rust(app).map((path) => ({ path, code: production(read(path)) })).filter(({ code }) => WAITS.test(code));
  const found = appHolders(files.map(({ code }) => code)).flatMap((holders, at) => holders.map(({ fn, line, held }) => {
    const { path } = files[at];
    return { name: `${path.slice(app.length + 1)} ${fn}`, at: `${path}:${line} holds ${held.join(", ")}` };
  }));
  assert.deepEqual(unlisted(found, STOPS_SOON), [], "keep a Weak and upgrade it again after the wait: the app may own this task, and then neither ever goes away");
  assert.deepEqual(outdated(found, STOPS_SOON), [], "lower the count, or remove what no longer waits like this");
});

const WAIT = "sleep(WAIT).await;";
const UP = "let Some(app) = weak.upgrade() else { return };";
const task = (body) => `impl AppCoordinator {\n fn go(&self) {\n  let weak = self.weak();\n  self.spawn(async move {\n${body}\n  });\n }\n}`;
const method = (head, body, owner = "AppCoordinator") => `impl ${owner} {\n ${head} {\n${body}\n }\n}`;
const around = (body) => method("fn go(&self, weak: Weak<Self>)", `if let Some(app) = weak.upgrade() {\n${body}\n}`);

const HELD = [
  task(`${UP}\n${WAIT}`),
  task(`while let Some(app) = weak.upgrade() {\napp.look();\n${WAIT}\n}`),
  method("fn go(self: &Arc<Self>)", `let app = Arc::clone(self);\nself.spawn(async move { loop { app.look(); ${WAIT} } });`),
  method("fn go(self: &Arc<Self>)", `let app = self.clone();\nself.spawn(async move { ${WAIT} app.look(); });`),
  method("async fn follow(self: &Arc<Self>)", `loop { ${WAIT} }`),
  method("async fn go(&self, ready: impl Fn() -> bool)", `loop { ${WAIT} }`),
  method("async fn apply(&self, app: &AppCoordinator)", "history_worker(app, move || prepare()).await;", "Load"),
  task(`let app = weak.upgrade().unwrap();\n${WAIT}`),
  task(`let app = weak.upgrade().unwrap().clone();\n${WAIT}`),
  task(`let app = weak.upgrade()?;\n${WAIT}`),
  task(`let app = match weak.upgrade() { Some(app) => app, None => return };\n${WAIT}`),
  task(`let app = match weak.upgrade() { Some(app) => { app } None => return };\n${WAIT}`),
  task(`let app = match weak.upgrade() { Some(app) if app.state() == READY => { app } _ => return };\n${WAIT}`),
  task(`let app = if let Some(app) = weak.upgrade() { app } else { return };\n${WAIT}`),
  task(`let app = weak.upgrade().filter(|app| app.ready());\n${WAIT}`),
  task(`let (Some(engine), Some(app)) = (engine(), weak.upgrade()) else { return };\n${WAIT}`),
  task(`${UP}\nlet other = app.clone();\ndrop(app);\n${WAIT}`),
  task(`${UP}\nlet other = app;\n${WAIT}`),
  task(`${UP}\nlet _ = app;\n${WAIT}`),
  task(`${UP}\nlet app = app.weak();\n${WAIT}`),
  task(`${UP}\nif ready { drop(app); }\n${WAIT}`),
  task(`match weak.upgrade().unwrap().kind() { Kind::Tab => { ${WAIT} } _ => {} }`),
  task(`${UP}\nlet timer = sleep(WAIT);\nselect(reply, timer).await;`),
  task(`${UP}\nselect(reply, Box::pin(timer(left))).await;`),
  task(`${UP}\nlet work = Work { app };\n${WAIT}`),
  around(`self.spawn(async move { ${WAIT} app.look(); });`),
  around(`let app = app;\nself.spawn(async move { ${WAIT} app.look(); });`),
  around(`let _ = app;\nself.spawn(async move { ${WAIT} app.look(); });`),
  around(`let other = app.clone();\nself.spawn(async move { ${WAIT} other.look(); });`),
  around(`let other = Arc::clone(&app);\nlet third = other.clone();\nself.spawn(async move { ${WAIT} third.look(); });`),
  around(`self.spawn(async move { let app = { prepare(); app }; ${WAIT} app.look(); });`),
  around(`self.spawn(async move { if let Some(app) = other.upgrade() { app.look(); } ${WAIT} app.look(); });`),
  around(`self.spawn(async move { let card = Card { app }; ${WAIT} card.show(); });`),
  method("async fn go(_: &AppCoordinator)", WAIT, "Load"),
  task(`${UP}\nspawn(async { ${WAIT} app.look(); });`),
  task(`${UP}\nlet app = app.weak();\nasync move { ${WAIT} app.upgrade(); }.await;`),
  task(`${UP}\nlet later = async move { ${WAIT} };\nlater.await;\napp.look();`),
  task(`${UP}\nlet later = async move { ${WAIT} };\nif ready { later.await; }\napp.look();`),
  task(`${UP}\nlet later = async move { ${WAIT} };\nif ready { drop(app); later.await; return; }\nlater.await;\napp.look();`),
  task(`${UP}\nlet later = async move { ${WAIT} };\nif ready { let later = other(); later.await; }\nlater.await;`),
  task(`let mut app = None;\nloop {\n${WAIT}\napp = weak.upgrade();\n}`),
];
const LET_GO = [
  task(`while let Some(app) = weak.upgrade() {\ndrop(app);\n${WAIT}\n}`),
  task(`if let Some(app) = weak.upgrade() { app.look(); }\n${WAIT}`),
  task(`${WAIT}\n${UP}\napp.look();`),
  task(`loop {\n${WAIT}\n${UP}\napp.look();\n}`),
  method("async fn apply(&self, app: &Weak<AppCoordinator>)", "history_worker(app, move || prepare()).await;", "Load"),
  method("fn go(&self)", `let search = self.clone();\nspawn(async move { ${WAIT} search.look(); });`, "Search"),
  task(`let ready = match weak.upgrade() { Some(app) => { app.ready() } None => return };\n${WAIT}`),
  task(`let ready = weak.upgrade().map(|app| app.ready());\n${WAIT}`),
  task(`let ready = weak.upgrade().filter(|app| app.ready()).is_some();\n${WAIT}`),
  task(`let app = weak.upgrade().unwrap().weak();\n${WAIT}`),
  task(`if weak.upgrade().is_none() { return; }\n${WAIT}`),
  task(`match weak.upgrade() { Some(app) => app.look(), None => { ${WAIT} } }`),
  task(`let Some(app) = weak.upgrade() else { ${WAIT} return };\napp.look();`),
  task(`${UP}\nlet app = drop(app);\n${WAIT}`),
  task(`${UP}\nlet other = app;\ndrop(other);\n${WAIT}`),
  task(`${UP}\nif ready { drop(app); ${WAIT} return; }\napp.look();`),
  task(`${UP}\nspawn(async move { ${WAIT} });`),
  task(`${UP}\nspawn(async { let app = 1; ${WAIT} look(app); });`),
  task(`${UP}\nspawn(async move { let app = 1; ${WAIT} look(app); });`),
  around(`self.spawn(async move { ${WAIT} view.app.look(); show(Card { app: 1 }); });`),
  around(`let other = app.clone();\nlet other = other.weak();\nself.spawn(async move { ${WAIT} other.upgrade(); });`),
  task(`${UP}\nlet later = async move { drop(app); ${WAIT} };\nlater.await;`),
  task(`${UP}\nlet weak = app.weak();\nlet later = async move { ${WAIT} weak.upgrade(); };\ndrop(app);\nlater.await;`),
  task(`${UP}\nlet later = async move { ${WAIT} };\nif ready { let later = other(); later.await; }`),
  task(`${UP}\nlet later = async move { ${WAIT} };\nspawn(later);`),
];

test("the rule finds each way a waiting task holds the app", () => {
  const found = appHolders([...HELD, ...LET_GO]).map((holders) => holders.length);
  assert.deepEqual(HELD.filter((_, at) => found[at] !== 1), [], "these hold the app across one wait");
  assert.deepEqual(LET_GO.filter((_, at) => found[HELD.length + at] !== 0), [], "these let go of the app in time");
});

function generated(count) {
  let seed = 7;
  const roll = (sides) => {
    seed = (seed + 0x6d2b79f5) | 0;
    let mixed = Math.imul(seed ^ (seed >>> 15), 1 | seed);
    mixed = (mixed + Math.imul(mixed ^ (mixed >>> 7), 61 | mixed)) ^ mixed;
    return ((mixed ^ (mixed >>> 14)) >>> 0) % sides;
  };
  const NAMES = ["a", "b", "c"];
  const anyName = () => NAMES[roll(NAMES.length)];
  const copy = ({ named, all }) => {
    const kept = all.map((one) => ({ ...one }));
    return { all: kept, named: Object.fromEntries(Object.entries(named).map(([name, one]) => [name, kept[all.indexOf(one)]])) };
  };
  const holds = ({ all }) => all.some((one) => one.live && one.strong);
  const steps = (scope, most) => Array.from({ length: roll(most) }, () => {
    const [to, from, kind] = [anyName(), anyName(), roll(8)];
    const source = scope.named[from]?.live ? scope.named[from] : null;
    const bind = (strong, value) => {
      scope.all.push((scope.named[to] = { strong, live: true }));
      return `let ${to} = ${value};`;
    };
    if (kind === 0) return bind(true, "weak.upgrade().unwrap()");
    if (kind === 1) return bind(false, "weak.upgrade().map(|app| app.ready())");
    if (kind === 2) return bind(true, "match weak.upgrade() { Some(app) => { app } None => return }");
    if (!source) return "look();";
    if (kind === 3) return bind(source.strong, `${from}.clone()`);
    if (kind === 4) return source.strong ? bind(false, `${from}.weak()`) : "look();";
    if (kind === 5) return `let _ = ${from};`;
    source.live = false;
    return kind === 6 ? bind(source.strong, from) : `drop(${from});`;
  });
  return Array.from({ length: count }, () => {
    const scope = { named: {}, all: [] };
    const lines = steps(scope, 7);
    const used = NAMES.filter((name) => scope.named[name]?.live && roll(2));
    const dropped = used.filter(() => roll(4) === 0);
    const own = roll(3) ? null : NAMES[roll(3)];
    const mine = used.filter((name) => name !== own || dropped.includes(name));
    const inside = mine.some((name) => scope.named[name].strong && !dropped.includes(name));
    const body = [...dropped.map((name) => `drop(${name});`), own ? `let ${own} = 1;` : "", WAIT, ...used.filter((name) => !dropped.includes(name)).map((name) => `${name}.look();`)].join(" ");
    const shape = roll(5);
    if (shape === 0) return { code: task([...lines, WAIT].join("\n")), want: holds(scope) };
    if (shape === 1) return { code: task([...lines, `spawn(async move { ${body} });`].join("\n")), want: inside };
    for (const name of mine) scope.named[name].live = false;
    if (shape === 2) return { code: task([...lines, `async move { ${body} }.await;`].join("\n")), want: inside || holds(scope) };
    lines.push(`let later = async move { ${body} };`);
    if (shape === 3) return { code: task([...lines, ...steps(scope, 4), "spawn(later);"].join("\n")), want: inside };
    const early = copy(scope);
    const branch = steps(early, 3);
    lines.push(`if ready {\n${[...branch, "later.await;", "return;"].join("\n")}\n}`, ...steps(scope, 3), "later.await;");
    return { code: task(lines.join("\n")), want: inside || holds(early) || holds(scope) };
  });
}

test("the rule agrees with 400 generated tasks whose answer is worked out on its own", () => {
  const tasks = generated(400);
  const found = appHolders(tasks.map(({ code }) => code));
  assert.ok(tasks.some(({ want }) => want) && tasks.some(({ want }) => !want));
  assert.deepEqual(tasks.filter(({ want }, at) => (found[at].length > 0) !== want).slice(0, 3), []);
});

test("a listed place can't gain another wait, and the list only shrinks", () => {
  const found = [{ name: "a.rs one", at: "a.rs:1" }, { name: "a.rs one", at: "a.rs:2" }];
  assert.deepEqual(unlisted(found, { "a.rs one": [2] }), []);
  assert.deepEqual(unlisted(found, { "a.rs one": [1] }), ["a.rs:1", "a.rs:2"]);
  assert.deepEqual(unlisted(found, {}), ["a.rs:1", "a.rs:2"]);
  assert.deepEqual(outdated(found, { "a.rs one": [3], "b.rs two": [1] }), ["a.rs one", "b.rs two"]);
});
