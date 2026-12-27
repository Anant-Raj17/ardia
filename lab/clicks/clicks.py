import json, os, re, subprocess, sys, time
from pathlib import Path
import lab

kind, side, cli = sys.argv[1], sys.argv[2], sys.argv[3]
name = f"{side}-{kind}"
t0 = time.monotonic()
result = {"kind": kind, "side": side}


def say(*a):
    print("IO", f"{time.monotonic() - t0:5.1f}s", *a, flush=True)


lab.PAGE = """<!doctype html><title>%s</title><body style="margin:0;background:%s;font:28px sans-serif">
<button id=b style="font:28px sans-serif;margin:40px;padding:20px">press</button><div id=n>0 clicks</div>
<script>const me=%s;let c=0;b.onclick=()=>{c++;n.textContent=c+' clicks';fetch('/log?p='+me+'&w=click',{keepalive:true})}</script>"""

TICK = (
    'window.n=0;const d=document.createElement("div");d.style.cssText="width:200px;height:200px;background:red";'
    'document.body.append(d);(function f(){n++;d.style.transform="translateX("+(n%300)+"px)";requestAnimationFrame(f)})();'
    'setInterval(()=>fetch("/log?p="+me+"&w=f"+n),500);1'
)


class X(lab.Lab):
    def __init__(self, name):
        super().__init__(name)
        if kind == "x11":
            q = dict(stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, start_new_session=True)
            self.procs.append(subprocess.Popen(["Xvfb", ":78", "-screen", "0", "1280x900x24"], **q))
            time.sleep(1.5)
            self.env = {k: v for k, v in self.env.items() if k != "WAYLAND_DISPLAY"}
            self.env.update(DISPLAY=":78", XDG_SESSION_TYPE="x11")
            self.procs.append(subprocess.Popen(["openbox"], env=self.env, **q))
            time.sleep(1)


L = X(name)
session = json.loads((lab.ROOT / "session.json").read_text())
session.setdefault("settings", {})["cliControl"] = True
L.extra = {"session.json": json.dumps(session), "onboarding.json": '{"version":1,"completedAt":1}'}
L.launch({"ARDIA_BACKGROUND": "0"}, ("--ozone-platform=x11",) if kind == "x11" else ())
exe = os.readlink(f"/proc/{L.ardia.pid}/exe")
result["engine_sha256"] = subprocess.run(["sha256sum", exe], capture_output=True, text=True).stdout.split()[0]
say("running", exe, result["engine_sha256"][:16])
env = {**L.env, "ARDIA_DATA_DIR": str(L.dir / "p"), "ARDIA_CONTROL_SOCKET": str(L.sock), "ARDIA_SOCKET": str(L.sock)}
env.pop("ARDIA_INSTANCE", None)


def run(*a, wait=70):
    b = time.monotonic()
    try:
        r = subprocess.run([cli, *a], env=env, capture_output=True, text=True, timeout=wait)
        out, code = (r.stdout + r.stderr).strip(), r.returncode
    except subprocess.TimeoutExpired:
        out, code = "", "timeout"
    took = time.monotonic() - b
    say(f"$ ardia {' '.join(a)[:60]!r} -> {code} in {took:.1f}s |", out[:700].replace("\n", " / "))
    return code, out, took


def tab(path):
    return next((t for t in L.tabs() if t.get("url", "").endswith(path)), None)


def script(path):
    return (
        "const p = await openTab('" + L.url(path) + "'); const a = [];"
        "for (let i = 0; i < 3; i++) { const t = Date.now(); await p.click('#b'); a.push(Date.now() - t); }"
        "return 'ms per click: ' + a.join(' ');"
    )


def clicks(label, path, args):
    before = L.count(path, "click")
    code, out, took = run(*args)
    time.sleep(0.5)
    m = re.search(r"ms per click: ([\d ]+)", out)
    row = {"exit": code, "seconds": round(took, 2), "arrived": L.count(path, "click") - before,
           "ms": [int(x) for x in m.group(1).split()] if m else None, "error": "outcome_unknown" if "outcome_unknown" in out else None}
    result.setdefault("clicks", {}).setdefault(label, []).append(row)
    say("CLICKS", label, json.dumps(row))


def frames(label, path, seconds=5):
    b = time.monotonic()
    time.sleep(seconds)
    got = [(int(w[1:]), t) for p, w, t in list(L.logs) if p == path and w.startswith("f") and t > b]
    fps = round((got[-1][0] - got[0][0]) / (got[-1][1] - got[0][1]), 1) if len(got) > 1 else None
    result.setdefault("frames", {})[label] = fps
    say("FRAMES", label, fps, "reports", len(got))


try:
    for _ in range(20):
        if "unreachable" not in run("browse", "tab", "list")[1]:
            break
        time.sleep(1)
    L.call("new_tab", url=L.url("front"))
    time.sleep(3)
    for n in (1, 2):
        clicks("script, background tab", f"back{n}", ("browse", "script", "-e", script(f"back{n}")))
        say("active", [(t.get("url", "")[-8:], t.get("active")) for t in L.tabs()])
        run("browse", "close")
    run("browse", "open", L.url("one"))
    for _ in range(2):
        clicks("ardia browse click, background tab", "one", ("browse", "click", "#b"))
    t = tab("/one")
    if t:
        ident = str(t.get("id", t.get("tab")))
        clicks("ardia call tabs.click, background tab", "one", ("call", "tabs.click", "--params", json.dumps({"tab": t.get("id", t.get("tab")), "x": 90, "y": 75})))
    run("browse", "eval", TICK)
    time.sleep(1)
    frames("background tab while the command holds it", "one")
    run("browse", "screenshot", str(L.out / "held.png"))
    result["screenshot_bytes"] = (L.out / "held.png").stat().st_size if (L.out / "held.png").exists() else 0
    L.shot("front") if kind == "wayland" else subprocess.run(["import", "-window", "root", str(L.out / "front.png")], env=L.env)
    if t:
        say("focus", str(L.call("tabs.focus", tab=t.get("id", t.get("tab"))))[:200])
        time.sleep(1.5)
        for _ in range(2):
            clicks("ardia browse click, shown tab", "one", ("browse", "click", "#b"))
        frames("shown tab", "one")
        L.call("new_tab", url=L.url("cover"))
        time.sleep(2)
        say("active", [(x.get("url", "")[-6:], x.get("active")) for x in L.tabs()])
        frames("sent to the background again, still held", "one")
    for p in os.listdir("/proc"):
        try:
            if p.isdigit() and re.search(r"ardia\S*\x00daemon", Path(f"/proc/{p}/cmdline").read_text(errors="replace")):
                os.kill(int(p), 9)
        except OSError:
            pass
    time.sleep(4)
    frames("background tab after the command is gone", "one")
    result["still_running"] = L.ardia.poll() is None
except Exception as e:
    result["problem"] = f"{type(e).__name__}: {e}"
    say("PROBLEM", result["problem"])
finally:
    L.close()
    (L.out / "result.json").write_text(json.dumps(result, indent=1))
