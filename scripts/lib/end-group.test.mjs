import assert from "node:assert/strict";
import { execFileSync, spawn } from "node:child_process";
import { once } from "node:events";
import { existsSync, readFileSync } from "node:fs";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import { endGroup } from "./end-group.mjs";
import { groupAlive, isAlive } from "./pid.mjs";

const repo = fileURLToPath(new URL("../..", import.meta.url));
const skip = process.platform === "win32" && "no process groups on Windows";

async function leaderWithChild(t, leaderExits) {
  const leader = spawn("bash", ["-c", `sleep 60 & echo $!; ${leaderExits ? "exit 0" : "wait"}`], { detached: true, stdio: ["ignore", "pipe", "ignore"] });
  t.after(() => endGroup(leader));
  const [printed] = await once(leader.stdout, "data");
  return { leader, child: Number(String(printed)) };
}

for (const leaderExits of [false, true]) {
  test(`it ends the child of a ${leaderExits ? "leader that has already exited" : "running leader"}, and returns once both are gone`, { skip }, async (t) => {
    const { leader, child } = await leaderWithChild(t, leaderExits);
    if (leaderExits && leader.exitCode === null) await once(leader, "exit");
    assert.ok(isAlive(child));
    await endGroup(leader);
    assert.equal(groupAlive(leader.pid), false);
    assert.deepEqual([leader.exitCode, leader.signalCode], leaderExits ? [0, null] : [null, "SIGKILL"]);
  });
}

test("a child that shares the test's own group is ended alone", { skip }, async () => {
  const child = spawn("sleep", ["60"], { stdio: "ignore" });
  await once(child, "spawn");
  await endGroup(child);
  assert.equal(child.signalCode, "SIGKILL");
});

test("a program that never started has nothing to end", { skip }, async () => {
  const child = spawn("/nowhere/no-such-program", [], { stdio: "ignore" });
  await once(child, "error");
  await endGroup(child);
});

test("script tests and their fixtures never delete a folder with retries", () => {
  const files = execFileSync("git", ["-C", repo, "ls-files", "-z", "scripts/*.test.mjs", "scripts/*-fixtures.mjs"], { encoding: "utf8", maxBuffer: 1 << 26 }).split("\0").filter((file) => file && existsSync(join(repo, file)));
  const retries = new RegExp(["max", "Retries: "].join(""));
  assert.deepEqual(files.filter((file) => retries.test(readFileSync(join(repo, file), "utf8"))), []);
});

test("a script that signals a process group expects EPERM too, macOS's answer when only zombies are left", () => {
  const files = execFileSync("git", ["-C", repo, "ls-files", "-z", "scripts"], { encoding: "utf8", maxBuffer: 1 << 26 }).split("\0").filter((file) => file && file !== "scripts/lib/end-group.test.mjs" && !file.startsWith("scripts/linux/") && existsSync(join(repo, file)));
  const node = /process\.kill\(-[^\n]*\s*\}\s*catch \(\w+\) \{(?![^}]*EPERM)[^}]*ESRCH/;
  const python = /suppress\(\s*ProcessLookupError\s*,?\s*\):\s*os\.killpg\(|os\.killpg\([^\n]*\n\s*except\s*\(?\s*ProcessLookupError\s*,?\s*\)?(?:\s+as\s+\w+)?\s*:/;
  assert.match('try { process.kill(-pid, "SIGKILL"); } catch (error) { if (error.code !== "ESRCH") throw error; }', node);
  const handler = (caught) => `try:\n    os.killpg(pid, 9)\nexcept ${caught}:\n    pass`;
  for (const caught of ["ProcessLookupError", "(ProcessLookupError)", "(ProcessLookupError,)", "ProcessLookupError as gone"]) assert.match(handler(caught), python);
  for (const caught of ["(ProcessLookupError, PermissionError)", "(PermissionError, ProcessLookupError)", "OSError"]) assert.doesNotMatch(handler(caught), python);
  const missing = files.filter((file) => /\.(?:mjs|js|py|sh)$|\/[^./]+$/.test(file)).filter((file) => {
    const text = readFileSync(join(repo, file), "utf8");
    return node.test(text) || python.test(text);
  });
  assert.deepEqual(missing, [], "use killGroup or endGroup from scripts/lib/end-group.mjs, or catch PermissionError as well");
});
