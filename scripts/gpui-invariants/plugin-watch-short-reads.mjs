import assert from "node:assert/strict";
import { test } from "node:test";
import { files, functionBody, production, read } from "../lib/gpui-source.mjs";

test("a plugin's watched folder that couldn't be read to the end is never compared as if it were whole (#17572)", () => {
  const host = "crates/ardia-app/src/plugins/v3/host/fs";
  const code = production(read(`${host}/watched.rs`));
  assert.doesNotMatch(code, /\.flatten\(\)|Result::ok\b/, "an entry that can't be read makes the read short, and is never just skipped");
  assert.match(functionBody(code, "update") ?? "", /if !seen\.whole \{[\s\S]*!is_gone\(path\)[\s\S]*\}[\s\S]*changes\(&self\.0, &now\)/, "after a short read, what is still there is kept before anything is compared");
  const comparing = files("crates/ardia-app/src/plugins/v3/host", (path) => path.endsWith(".rs")).filter((path) => /"removed"/.test(production(read(path))));
  assert.deepEqual(comparing, [`${host}/watched.rs`], "compare watched folders with Watched::update");
  const watch = production(read(`${host}.rs`));
  assert.match(functionBody(watch, "rescan") ?? "", /let whole = seen\.whole\(\);[\s\S]*\n\s*whole\n/, "a scan says whether it was whole");
  assert.match(watch, /scan::coalesced\(scan\)/, "so a short one is tried again");
});
