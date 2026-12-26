import assert from "node:assert/strict";
import { test } from "node:test";
import { app, functionBody, production, read, rust } from "../lib/gpui-source.mjs";

const bodyOf = (path, name) => functionBody(production(read(`${app}/${path}`)), name) ?? "";

test("everything that stops at quit gets the quit's one deadline (#14049)", () => {
  const extras = bodyOf("coordinator/quit/extras.rs", "stop_extras_here");
  assert.match(extras, /self\.retire_plugins_v3_by\(deadline\)/, "plugins stop within the quit's deadline");
  assert.match(extras, /self\.stop_control_socket_by\(deadline\)/, "the control socket stops within it too");
  assert.match(bodyOf("boot.rs", "run_standalone"), /\.stop_control_socket_by\(quit_by\)/, "also in the app without an engine host");
  assert.match(bodyOf("coordinator/launch.rs", "retire_plugins_v3_by"), /\.shutdown_by\(deadline\)/, "and don't start a limit of their own");
  assert.doesNotMatch(bodyOf("plugins/v3/manager_ops.rs", "shutdown_by"), /SHUTDOWN_BUDGET|Instant::now\(\)\s*\+/, "the plugin manager uses the quit's deadline and starts no limit of its own");
  assert.match(bodyOf("plugins/v3/manager_safe.rs", "stop_hot_reload"), /stops\.stop_on_a_thread\([\s\S]*\.stop\(\)/, "hot reload stops on a thread the quit waits for only until its deadline");
  const hosted = bodyOf("hosted_desktop/mod.rs", "let_go_then");
  assert.match(hosted, /coordinator\.stop_extras_by\(deadline\)/, "the last stop is bounded, because the watchdog is already off");
  assert.match(hosted, /stop\(deadline\)/, "services stop within the same deadline");
  assert.match(hosted, /if settings_ended && extras_ended && services_ended &&/, "the data folder stays locked while something may still write to it");
});

test("only the bounded stop waits for plugins and watchers on the main thread (#14049)", () => {
  const callers = rust(app).filter((path) => /\.stop_extras_here\(/.test(production(read(path))));
  assert.deepEqual(callers.sort(), [`${app}/boot/shutdown.rs`, `${app}/coordinator/quit/extras.rs`], "call stop_extras_by from anywhere else");
});
