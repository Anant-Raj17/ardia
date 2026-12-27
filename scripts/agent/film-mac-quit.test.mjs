import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { fileURLToPath } from "node:url";
import { makeBadgePng } from "./film-flow-lib.mjs";
import {
  FPS, LEAD_MS, SCHEDULE, engineNamed, filmMs, filmStart, markerFrames, parseArgs, quitTwice, recordSeconds, schedule, sideArgs, surprises, testSite, verdict, writeInPage,
} from "./film-mac-quit-lib.mjs";

const script = fileURLToPath(new URL("./film-mac-quit", import.meta.url));
const NEEDED = ["--before", "a.app", "--after", "b.app", "--out", "out"];
const [ONE, TWO, THREE, SHARED] = ["1", "2", "3", "4"].map((digit) => digit.repeat(40));
const TABLE = `# key, release, sum\n${ONE}\tengine-111\tsum-1\n${TWO}\t0.2.33\tsum-2\n${THREE}\tengine-333\tsum-3\t${SHARED}\n${ONE.slice(0, 8)}${TWO.slice(8)}\tengine-12\tsum-4\n`;

function fakeClock({ slow = {} } = {}) {
  let time = 5000;
  return { now: () => time, wait: async (ms) => { time += ms; }, pass: (what) => { time += slow[what] ?? 0; } };
}

test("the command line names its cases, engines and expectations, and refuses anything else", () => {
  const plain = parseArgs(NEEDED);
  assert.deepEqual(plain.cases.map(({ name }) => name), ["warning-dock", "download-dock", "page-cli"]);
  assert.deepEqual([plain.engines, plain.expect], [{}, []]);
  const full = parseArgs([...NEEDED, "--case", "page:dock,page:cli:escape", "--after-engine", "2222222", "--expect", "before=behind,after=cancelled"]);
  assert.deepEqual(full.cases, [{ question: "page", quit: "dock", key: undefined, name: "page-dock" }, { question: "page", quit: "cli", key: "escape", name: "page-cli-escape" }]);
  assert.deepEqual([full.engines, full.expect], [{ after: "2222222" }, [{ side: "before", about: "place", wanted: "behind" }, { side: "after", about: "answer", wanted: "cancelled" }]]);
  for (const [extra, says] of [
    [["--case", "page:menu"], /page:menu isn't a case/],
    [["--case", "page:cli:tab"], /page:cli:tab isn't a case/],
    [["--expect", "after=gone"], /after=gone isn't an expectation/],
    [["--engine", "x"], /--engine isn't an option/],
    [["--case", "--expect"], /--case needs a value/],
    [["constructor", "x"], /constructor isn't an option/],
  ]) assert.throws(() => parseArgs([...NEEDED, ...extra]), says);
  assert.throws(() => parseArgs(NEEDED.slice(2)), /--before is missing/);
});

test("--help prints the header, and a film anywhere but GitHub's own Macs is refused", () => {
  const start = (args, env) => spawnSync(process.execPath, [script, ...args], { encoding: "utf8", env: { PATH: process.env.PATH, ...env }, timeout: 30_000 });
  const help = start(["--help"]);
  assert.equal(help.status, 0, help.stderr);
  assert.match(help.stdout, /^Films what a second quit does/);
  assert.doesNotMatch(help.stdout, /^import/m);
  for (const env of [{}, { GITHUB_ACTIONS: "true", RUNNER_ENVIRONMENT: "self-hosted" }]) {
    const refused = start(NEEDED, env);
    assert.equal(refused.status, 64, refused.stderr);
    assert.match(refused.stderr, /only on GitHub's own Macs/);
  }
});

test("an engine is picked by its key from the table, and an unclear one is refused", () => {
  const url = (wanted) => engineNamed(wanted, TABLE).url.split("/download/")[1];
  assert.equal(url(THREE), `engine-333/ArdiaCore-${SHARED.slice(0, 12)}.tar.xz`, "published under another key");
  assert.equal(url("2222222"), `v0.2.33/ArdiaCore-${TWO.slice(0, 12)}.tar.xz`, "a release of the app");
  assert.equal(engineNamed(ONE, TABLE).sha256, "sum-1");
  assert.throws(() => engineNamed("1111111", TABLE), /names 2 engines/);
  for (const unknown of ["5555555", "222", "../x", ""]) assert.throws(() => engineNamed(unknown, TABLE), /names 0 engines/);
});

test("typing counts only once the page itself reports the whole text", async () => {
  const clock = fakeClock();
  const page = { text: "", keys: 0 };
  const type = (lands) => writeInPage({
    write: (text) => { page.keys += 1; page.text = lands(page.keys, text); },
    written: () => page.text,
    wait: clock.wait,
  });
  assert.equal(await type((turn, text) => (turn === 1 ? "" : turn === 2 ? text.slice(3) : text)), 3, "lost, then cut short, then whole");
  page.keys = 0;
  await assert.rejects(type((_, text) => text.slice(1)), /reported "ear Ardia" instead of "Dear Ardia" after 5 tries/);
  assert.equal(page.keys, 5);
});

test("both sides follow the same clock, however long each step takes", async () => {
  const film = async (slow, key) => {
    const clock = fakeClock({ slow });
    const began = clock.now();
    const steps = [];
    const step = (what, answer) => () => { steps.push([what, clock.now() - began]); clock.pass(what); return answer; };
    const seen = await quitTwice({ at: schedule(clock), quit: step("quit", "asked"), bringBack: step("back"), look: step("look", { front: "ardia" }), press: key && step("press") });
    return { steps, seen };
  };
  const quick = await film({});
  assert.deepEqual(quick.steps, [["quit", 1000], ["look", 4000], ["back", 4500], ["look", 6000], ["quit", 6500], ["look", 9500]]);
  assert.deepEqual((await film({ quit: 1500, look: 300, back: 900 })).steps, quick.steps);
  assert.deepEqual([quick.seen.answers, quick.seen.pressed], [["asked", "asked"], undefined]);
  assert.deepEqual((await film({}, "escape")).steps.slice(6), [["press", 9750], ["look", 11_500]], "a key comes after everything else");
  await assert.rejects(film({ back: 2100 }), /the step for 6000 ms came 600 ms late/);
  for (const [key, last] of [[undefined, SCHEDULE.end], ["escape", SCHEDULE.answered]]) assert.ok(last < filmMs(key) && recordSeconds(key) * 1000 > LEAD_MS + filmMs(key), "the recording outlasts the film");
});

test("a film counts only when the first quit asked and the other app came back", () => {
  const ardia = { front: "ardia", windows: 2, running: true };
  const other = { front: "other", windows: 2, running: true };
  const start = { front: "other", windows: 1, running: true };
  const seen = { asked: ardia, behind: other, again: ardia };
  assert.deepEqual(verdict(start, seen), { place: "front", answer: undefined });
  assert.equal(verdict(start, { asked: other, behind: other, again: other }).place, "behind");
  const after = (pressed) => verdict(start, { ...seen, pressed }).answer;
  assert.deepEqual([after(ardia), after({ ...ardia, windows: 1 }), after({ ...ardia, windows: 0, running: false })], ["open", "cancelled", "quit"]);
  for (const [change, says] of [
    [{ asked: { ...ardia, running: false } }, /first quit ended Ardia/],
    [{ asked: { ...ardia, windows: 1 } }, /opened no question: Ardia had 1 windows before it and 1 after/],
    [{ behind: ardia }, /other app didn't come back/],
    [{ again: { ...ardia, running: false } }, /second quit ended Ardia/],
  ]) assert.throws(() => verdict(start, { asked: ardia, behind: other, again: ardia, ...change }), says);
});

test("an expectation is checked only on its own side and where it applies", () => {
  const films = [{ name: "a", side: "before", place: "behind" }, { name: "a", side: "after", place: "front" }, { name: "b", side: "after", place: "front", answer: "open" }];
  const expect = (text) => parseArgs([...NEEDED, "--expect", text]).expect;
  assert.deepEqual(surprises(films, expect("before=behind,after=front")), []);
  assert.deepEqual(surprises(films, expect("after=cancelled,before=front")), ["a before: expected front, but it was behind", "b after: expected cancelled, but it was open"]);
});

test("the film starts where the marker leaves the screen and must last until it is back", () => {
  const corner = (...runs) => runs.flatMap(([shown, count]) => Array(count).fill(shown));
  const [length, whole] = [filmMs(), (filmMs() / 1000) * FPS];
  assert.equal(filmStart(corner([true, 54], [false, whole + 9], [true, 1]), length), 54 / FPS);
  assert.throws(() => filmStart(corner([false, 400]), length), /started after the marker was gone/);
  assert.throws(() => filmStart([], length), /started after the marker was gone/);
  assert.throws(() => filmStart(corner([true, 400]), length), /never left/);
  assert.throws(() => filmStart(corner([true, 54], [false, whole + 9]), length), /never came back, so the recording broke off/);
  assert.throws(() => filmStart(corner([true, 54], [false, whole - 60], [true, 9]), length), /came back after 8\.0 s/);
  assert.deepEqual(markerFrames(Buffer.from([255, 0, 254, 0, 0, 0, 200, 60, 190, 255, 255, 255])), [true, false, true, false]);
});

test("each side is cut to the same length with a caption for every step", () => {
  const args = sideArgs({ movie: "in.mov", start: 1.8, length: 12_000, captions: [{ image: "0.png", from: 0, to: 1000 }, { image: "1.png", from: 1000, to: 4500 }], out: "out.mp4" });
  const graph = args[args.indexOf("-filter_complex") + 1];
  assert.match(graph, /trim=start=1\.800,.*trim=duration=12,/);
  assert.match(graph, /between\(t,0,0\.999\).*between\(t,1,4\.499\)/);
  assert.deepEqual([args[args.indexOf("-map") + 1], args.at(-1)], ["[v2]", "out.mp4"]);
  assert.notDeepEqual(makeBadgePng("Q"), makeBadgePng(" "), "the captions need a Q");
});

test("the page reports what is typed and when it is asked to leave, and the download never ends by itself", async (t) => {
  const site = await testSite();
  t.after(() => site.close());
  const letter = await (await fetch(`${site.url}/letter`)).text();
  for (const needs of ["/ready", "/written/", "/asked", "beforeunload", "t.select()"]) assert.ok(letter.includes(needs), needs);
  assert.equal(site.ready, false);
  assert.match(await (await fetch(`${site.url}/`)).text(), /"\/ready"/, "the first page says when Ardia can load pages");
  const say = (what, body = "") => fetch(`${site.url}/${what}`, { method: "POST", body });
  for (const [what, body] of [["ready"], ["written/1", "G"], ["written/5", "Grüße"], ["written/4", "Grüß"], ["asked"]]) await say(what, body);
  assert.deepEqual([site.ready, site.written, site.asked], [true, "Grüße", 1], "a letter that comes late changes nothing");
  site.reset();
  await say("written/1", "D");
  assert.deepEqual([site.ready, site.written, site.asked], [false, "D", 0], "the next page starts over");
  const slow = await fetch(`${site.url}/slow.bin`);
  assert.match(slow.headers.get("content-disposition"), /attachment/);
  const { value } = await slow.body.getReader().read();
  assert.ok(value.length > 0 && value.length < Number(slow.headers.get("content-length")));
});

test("the Mac tool answers every question the script asks", () => {
  const source = (name) => readFileSync(new URL(name, import.meta.url), "utf8");
  const asked = new Set([...source("./film-mac-quit-lib.mjs").matchAll(/\bask\("(\w+)"|spawn\(desk, \["(\w+)"/g)].map(([, one, two]) => one ?? two));
  const answered = new Set([...source("./film-mac-quit.mm").matchAll(/\[what isEqual:@"(\w+)"\]/g)].map(([, name]) => name));
  assert.deepEqual([...asked].sort(), [...answered].sort());
});
