import assert from "node:assert/strict";
import { test } from "node:test";
import { app, functionBody, production, read, rust, state, ui } from "../lib/gpui-source.mjs";

const bodyOf = (path, name) => functionBody(production(read(path)), name) ?? "";

test("a profile's extension search engines are read again after every extension change and load (#13179)", () => {
  assert.match(bodyOf(`${app}/extensions/changes.rs`, "extensions_changed"), /self\.extension_search_engines_changed\(profile_filter\)/, "a removed extension's engine must not stay the default");
  assert.match(bodyOf(`${app}/reconcile.rs`, "sync_profile_scripts"), /self\.read_search_engines_at_launch\(profile\)/, "a list saved by an older version is refreshed after launch");
  const reads = `${app}/extensions/changes/search_engines.rs`;
  assert.match(bodyOf(reads, "read_search_engines_after"), /\.ask\(\)[\s\S]*self\.read_later\(/, "a change makes older reads worthless at once, not only when its own read starts");
  assert.equal(bodyOf(reads, "read_search_engines").match(/\.read_again\(/g)?.length, 2, "a read is tried again when the profile can't be looked up, and when the engine's answer is no use");
  assert.match(bodyOf(reads, "read_again"), /\.failed\(read\)[\s\S]*self\.read_later\(/, "but only as often as Reads allows");
  assert.match(bodyOf(reads, "extension_engine"), /!valid_search_template\(&url\)[\s\S]*\.filter\(\|url\| valid_search_template\(url\)\)/, "both addresses pass the check that an engine added by hand passes");
});

test("the saved records of extension search engines are only read through a profile (#13179)", () => {
  const readsAllProfiles = [app, state, ui]
    .flatMap(rust)
    .filter((path) => !/\/tests?(?:\/|\.rs)|_tests\.rs$/.test(path))
    .filter((path) => /\.extension_search_engines\b(?!\()/.test(production(read(path))));
  assert.deepEqual(
    readsAllProfiles.sort(),
    [
      `${app}/config_settings.rs`,
      `${app}/control_ops/settings.rs`,
      `${app}/extensions/changes/search_engines.rs`,
      `${app}/import_run/search_engine.rs`,
      `${app}/selection_search.rs`,
      `${state}/actions/profile_moves.rs`,
      `${state}/actions/profile_ops.rs`,
      `${state}/state/search_engines.rs`,
      `${ui}/import/engine_offer.rs`,
      `${ui}/settings/subpages.rs`,
    ].sort(),
    "use BrowserState::search_engines(profile) or default_search_engine(profile); this list only shrinks (#13665)",
  );
});
