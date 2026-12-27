import pathlib, subprocess, re, time
A = "crates/ardia-app/src/"
F = [
("theme watcher isn't counted", A+"config_theme/watching.rs", "            stops.stop_on_a_thread(\"ardia-theme-unwatch\", move || {\n                ManuallyDrop::into_inner(watcher).stop();\n                true\n            });\n", "            let _ = &stops;\n            ManuallyDrop::into_inner(watcher).stop_by(Instant::now());\n"),
("script worker isn't waited for", A+"user_scripts.rs", "            stops.wait_for(worker);\n", "            let _ = (&stops, worker);\n"),
("script worker counts as ended at once", A+"user_scripts.rs", "                let _running = running;\n", "                drop(running);\n"),
("scan isn't waited for", A+"plugins/v3/manager_ops.rs", "        closed.ended &= under_way.scans.is_none_or(|scans| scans.by(deadline));\n", "        let _ = under_way.scans;\n"),
("scan counts as ended at once", A+"plugins/v3/hot_reload/mod.rs", "            let _running = running;\n", "            drop(running);\n"),
("update on its way isn't waited for", A+"plugins/v3/manager_ops.rs", "            closed.ended &= updates.by(deadline) && self.journal.finish_by(deadline);\n", "            let _ = updates;\n"),
("journal isn't saved after the last update", A+"plugins/v3/manager_ops.rs", "updates.by(deadline) && self.journal.finish_by(deadline)", "updates.by(deadline)"),
("extras forget the theme and the scripts", A+"coordinator/quit/extras.rs", " && stops.ended_by(deadline)", ""),
("looking says a stop that never began is done", A+"quit_stops.rs", "*stopped == Stopped::Everything", "*stopped != Stopped::LeftRunning"),
("a timeout counts as ended", A+"quit_stops.rs", "self.0.recv_timeout(left) == Err(RecvTimeoutError::Disconnected)", "self.0.recv_timeout(left).is_err()"),
("work under way is ignored", A+"quit_stops.rs", "stopped && self.others.iter().all(|one| one.by(deadline))", "stopped"),
("a later stop forgets what is left", A+"quit_stops.rs", "stop() && before != Stopped::LeftRunning", "stop() && before != Stopped::Everything"),
("the socket goes on accepting", A+"coordinator/control_socket.rs", "            server.stop_accepting();\n", ""),
("the app without a host forgets its extras", A+"boot.rs", "        LEFT_RUNNING.store(true, std::sync::atomic::Ordering::Release);\n", ""),
]
T = "quit_stops:: quit::extras:: config_theme::tests::stopping user_scripts::tests::a_quit hot_reload::recover_tests::a_quit closing_counts".split()
def run(*c): return subprocess.run(c, capture_output=True, text=True)
for name, f, o, n in F:
    p = pathlib.Path(f); s = p.read_text(); began = time.time()
    if s.count(o) != 1: print("QUIT NOT PLANTED", name, s.count(o), flush=True); continue
    p.write_text(s.replace(o, n))
    g = run("node", "--test", "scripts/gpui-invariants.test.mjs"); guard = "one-deadline" in g.stdout + g.stderr or g.returncode != 0
    r = run("timeout", "900", "cargo", "test", "-p", "ardia-app", "--lib", "--", *T); out = r.stdout + r.stderr
    failed = sorted(set(re.findall(r"^test (\S+) \.\.\. FAILED", out, re.M))); built = "test result" in out
    print("QUIT FAULT", "CAUGHT" if failed or guard else "MISSED", "|", name, "| tests:", ", ".join(x.split("::")[-1] for x in failed) or ("-" if built else "DID NOT BUILD " + " ".join(re.findall(r"^error.*", out, re.M)[:2])), "| guard:", "yes" if guard else "no", "|", round(time.time() - began), "s", flush=True)
    p.write_text(s)
