import assert from "node:assert/strict";
import { spawn, spawnSync } from "node:child_process";
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import { setTimeout as sleep } from "node:timers/promises";

const START = readFileSync(new URL("../infra/telemetry/clickhouse/start.sh", import.meta.url), "utf8");

const SERVER = `#!/bin/bash
stop() {
  trap '' TERM
  echo stopping >> "$AT/log"
  for _ in 1 2 3 4 5 6 7 8 9 10; do
    kill -0 "$PPID" 2>/dev/null || { echo "killed while stopping" >> "$AT/log"; exit 9; }
    sleep 0.05
  done
  echo stopped >> "$AT/log"
  exit 0
}
trap stop TERM
echo started >> "$AT/log"
while [ ! -e "$AT/crash" ]; do sleep 0.02; done
exit 3
`;

const CLIENT = `#!/bin/bash
echo "query $*" >> "$AT/log"
case "$*" in
  *--multiquery*) cat > /dev/null; exit "$SCHEMA_STATUS" ;;
  *"SELECT DISTINCT table"*) echo "$TABLES" ;;
  *OPTIMIZE*) while ! grep -q '^stopped' "$AT/log"; do sleep 0.02; done; exit 1 ;;
esac
`;

function start(t, { schemaStatus = 0, tables = "" } = {}) {
  const at = mkdtempSync(join(tmpdir(), "clickhouse-start-"));
  const bin = join(at, "bin");
  mkdirSync(bin);
  writeFileSync(join(at, "schema.sql"), "SELECT 1;\n");
  writeFileSync(join(at, "entrypoint.sh"), SERVER, { mode: 0o755 });
  writeFileSync(join(bin, "clickhouse"), CLIENT, { mode: 0o755 });
  const script = START.replaceAll("/data/", `${at}/data/`).replaceAll("/etc/ac/schema.sql", `${at}/schema.sql`).replaceAll("/entrypoint.sh", `${at}/entrypoint.sh`);
  const outside = script.replaceAll(at, "").match(/(?<![\w.])\/(?!bin\/bash\b|dev\/null\b|data\/|schema\.sql\b|entrypoint\.sh\b|,)[\w.]+/g);
  assert.equal(outside, null, "the copy under test touches only its own folder");
  writeFileSync(join(at, "start.sh"), script, { mode: 0o755 });
  const child = spawn("/bin/bash", ["--norc", join(at, "start.sh")], {
    detached: true,
    stdio: ["ignore", "ignore", "pipe"],
    env: { PATH: `${bin}:/usr/bin:/bin`, AT: at, SCHEMA_STATUS: String(schemaStatus), TABLES: tables, CLICKHOUSE_ADMIN_PASSWORD: "test" },
  });
  let errors = "";
  child.stderr.on("data", (chunk) => (errors += chunk));
  let exit;
  const closed = new Promise((resolve) => child.on("close", (code, signal) => resolve((exit = { code, signal }))));
  t.after(async () => {
    try {
      process.kill(-child.pid, "SIGKILL");
    } catch {}
    await closed;
    rmSync(at, { recursive: true, force: true });
  });
  const log = () => (existsSync(join(at, "log")) ? readFileSync(join(at, "log"), "utf8") : "");
  const until = async (what, holds) => {
    const deadline = Date.now() + 10_000;
    while (!holds()) {
      assert.ok(Date.now() < deadline, `${what} within 10 s, exit ${JSON.stringify(exit)}, log:\n${log()}${errors}`);
      await sleep(10);
    }
  };
  const children = () => spawnSync("ps", ["-A", "-o", "ppid=,pid="], { encoding: "utf8" }).stdout.split("\n").filter((line) => Number(line.trim().split(/\s+/)[0]) === child.pid).length;
  return {
    child,
    log,
    logged: (line) => until(`"${line}" is logged`, () => log().includes(line)),
    serving: () => until("start.sh waits only for the server", () => log().includes("SELECT DISTINCT table") && children() === 1),
    exits: async () => {
      await until("start.sh exits", () => exit);
      return exit;
    },
    crash: () => writeFileSync(join(at, "crash"), ""),
  };
}

const lastWord = (log) => log.trim().split("\n").at(-1);

test("SIGTERM lets ClickHouse finish shutting down before the container's first process exits", async (t) => {
  const run = start(t);
  await run.serving();
  run.child.kill("SIGTERM");
  assert.deepEqual(await run.exits(), { code: 0, signal: null });
  assert.equal(lastWord(run.log()), "stopped");
});

test("a second SIGTERM doesn't cut the shutdown short", async (t) => {
  const run = start(t);
  await run.serving();
  run.child.kill("SIGTERM");
  await run.logged("stopping");
  run.child.kill("SIGTERM");
  assert.deepEqual(await run.exits(), { code: 0, signal: null });
  assert.equal(lastWord(run.log()), "stopped");
});

test("SIGTERM during a long OPTIMIZE stops ClickHouse at once", async (t) => {
  const run = start(t, { tables: "otel_logs" });
  await run.logged("OPTIMIZE TABLE telemetry.otel_logs FINAL");
  run.child.kill("SIGTERM");
  assert.deepEqual(await run.exits(), { code: 0, signal: null });
  assert.match(run.log(), /^stopped$/m);
});

test("a schema that fails stops ClickHouse and fails the deploy", async (t) => {
  const run = start(t, { schemaStatus: 1 });
  assert.deepEqual(await run.exits(), { code: 1, signal: null });
  assert.equal(lastWord(run.log()), "stopped");
});

test("a server that crashes passes its own exit code on", async (t) => {
  const run = start(t);
  await run.serving();
  run.crash();
  assert.deepEqual(await run.exits(), { code: 3, signal: null });
});
