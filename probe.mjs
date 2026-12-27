import http from "node:http";
import fs from "node:fs";
import path from "node:path";
import { launch, sleep, freePort } from "./scripts/lib/instance.mjs";
import { seedSession, LOGIN_PAGES } from "./.agents/skills/release/scripts/gpui-update-carryover.mjs";
import { keychainProblem, madeUpLogin } from "./.agents/skills/release/scripts/lib/saved-login.mjs";

const [work, bundle, parallel, minutes] = [process.argv[2], process.argv[3], Number(process.argv[4]), Number(process.argv[5])];
const until = Date.now() + minutes * 60_000;
const say = (...what) => console.log("PROOF", ...what);
const html = (page) => `<!doctype html><title>Carryover ${page}</title><h1>${page}</h1><form><input name="username" autocomplete="username"><input type="password" autocomplete="current-password"></form>\n`;
let launches = 0, slow = 0, navigations = 0;
const times = { password: [], back: [] };

async function one(slot, n) {
  const seen = [];
  const server = http.createServer((ask, reply) => {
    seen.push([Date.now(), ask.url]);
    reply.setHeader("content-type", "text/html");
    reply.end(html(path.basename(ask.url, ".html")));
  });
  await new Promise((r) => server.listen(0, "127.0.0.1", r));
  const origin = `http://127.0.0.1:${server.address().port}`;
  const home = path.join(work, `home-${slot}-${n}`);
  const docs = path.join(home, "Library/Application Support", bundle);
  fs.mkdirSync(docs, { recursive: true });
  const log = path.join(work, `app-${slot}-${n}.log`);
  let instance;
  const began = Date.now();
  const at = () => ((Date.now() - began) / 1000).toFixed(1);
  const notes = [];
  let bad = false;
  try {
    instance = await launch(path.join(work, `app${slot}`, "Ardia.app"), { data: docs, port: await freePort(), session: seedSession(origin), log, env: { HOME: home, CFFIXED_USER_HOME: home, ARDIA_DATA_DIR: null }, switches: "--disable-backgrounding-occluded-windows" });
    launches += 1;
    const unsafe = await keychainProblem(instance);
    if (unsafe) throw new Error(unsafe);
    notes.push(`${at()} started`);
    await sleep(8000);
    for (let round = 0; round < 3; round += 1) for (const [profile, name] of Object.entries(LOGIN_PAGES)) {
      const url = `${origin}/${name}.html`;
      const page = await instance.page((t) => t.url === url, { timeout: 15_000 });
      const go = async (kind, to) => {
        const [start, stamp] = [performance.now(), at()];
        let how = "answered";
        try { const r = await page.send("Page.navigate", { url: to }, { timeout: 100_000 }); if (r?.errorText) how = r.errorText; } catch (error) { how = error.message; }
        const ms = Math.round(performance.now() - start);
        const asked = seen.filter(([when, what]) => what === `/${name}.html` && when >= began + Number(stamp) * 1000 - 100).map(([when]) => `${((when - began) / 1000).toFixed(1)}`);
        times[kind].push(ms); navigations += 1;
        if (ms > 2000 || how !== "answered") { bad = true; slow += 1; notes.push(`${stamp} SLOW ${profile} round ${round} ${kind}: ${ms} ms, ${how}, server asked at ${asked.join(",") || "never"}`); }
      };
      await go("password", "chrome://password-manager/passwords");
      const ready = Date.now() + 60_000;
      while (Date.now() < ready && !(await page.eval(`typeof globalThis.chrome?.passwordsPrivate?.addPassword === "function"`).catch(() => false))) await sleep(100);
      if (!round) { const login = madeUpLogin(); await page.eval(`chrome.passwordsPrivate.addPassword(${JSON.stringify({ url, username: login.username, password: login.password, note: "", useAccountStore: false })}).then(() => true, () => false)`).catch(() => notes.push(`${at()} no answer to addPassword`)); }
      await go("back", url);
      page.close();
      await sleep(300);
    }
  } catch (error) { bad = true; notes.push(`${at()} STOPPED ${error.message.slice(0, 200)}`); }
  instance?.kill("SIGKILL");
  server.close(); server.closeAllConnections();
  const lines = fs.existsSync(log) ? fs.readFileSync(log, "utf8").split("\n") : [];
  if (bad || n === 0) {
    say(`== launch ${slot}-${n}, began ${new Date(began).toISOString()}`);
    for (const note of notes) say(note);
    for (const [when, what] of seen.slice(0, 14)) say(`server ${((when - began) / 1000).toFixed(1)} ${what}`);
    for (const line of lines.filter((line) => /blocker|hold|ublock|navigations|ready|slow|ERROR|WARN/i.test(line)).slice(0, 45)) say("log", line.slice(0, 260));
  }
  await sleep(500);
  fs.rmSync(home, { recursive: true, force: true });
}

const summary = (list) => { const sorted = [...list].sort((a, b) => a - b); return sorted.length ? `${sorted.length} loads, median ${sorted[sorted.length >> 1]} ms, 95% ${sorted[Math.floor(sorted.length * 0.95)]} ms, slowest ${sorted.at(-1)} ms` : "none"; };
await Promise.all(Array.from({ length: parallel }, async (_, slot) => { for (let n = 0; Date.now() < until; n += 1) await one(slot, n); }));
say(`SUMMARY ${launches} launches, ${navigations} page loads, ${slow} slow; password page: ${summary(times.password)}; back: ${summary(times.back)}`);
