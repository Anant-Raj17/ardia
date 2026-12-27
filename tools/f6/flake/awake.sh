set -uo pipefail
W=$(mktemp -d); true
python3 - <<'P'
import re
now='std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() % 1_000_000'
M='crates/ardia-webkit/src/page/macos/'
def edit(p,*pairs):
    s=open(p).read()
    for a,b in pairs:
        assert s.count(a)==1,(p,s.count(a),a[:70]); s=s.replace(a,b)
    open(p,'w').write(s)
say=lambda t,*a: 'eprintln!("AT {} '+t+'", '+', '.join([now,*a])+');'
edit('crates/ardia-app/tests/macos_harnesses/webkit_native.rs',
('            let came = placed && arrives(path, &|| step(&tab, &web));\n',"""            let awake = std::env::var("F6_AWAKE").is_ok();
            let known = web.respondsToSelector(sel!(_isPageVisibilityHidden));
            let prefs: Retained<AnyObject> = unsafe { let all: Retained<AnyObject> = msg_send![&*web, configuration]; msg_send![&*all, preferences] };
            let can: bool = unsafe { msg_send![&*prefs, respondsToSelector: sel!(_setPageVisibilityBasedProcessSuppressionEnabled:)] };
            if awake && can { let _: () = unsafe { msg_send![&*prefs, _setPageVisibilityBasedProcessSuppressionEnabled: false] }; pump(Duration::from_millis(200)); }
            let process: i32 = unsafe { msg_send![&*web, _webProcessIdentifier] };
            let ps = |id: String| std::process::Command::new("/bin/ps").args(["-o", "state=,pri=", "-p", &id]).output().map(|o| String::from_utf8_lossy(&o.stdout).trim().to_owned()).unwrap_or_default();
            eprintln!("PRIORITY awake={awake} can={can} {known} page process {} | test {}", ps(process.to_string()), ps(std::process::id().to_string()));
            let began = Instant::now();
            let came = placed && arrives(path, &|| step(&tab, &web));
            eprintln!("TOOK lost {name} {:.1} s came={came}", began.elapsed().as_secs_f64());
"""))
P
cat > "$W/cut.py" <<'P'
import sys
L=open(sys.argv[1],errors="replace").read().split("\n")
bad=next((i for i,l in enumerate(L) if (l.startswith("TOOK lost") and "came=false" in l) or "lost=false, came=true" in l),None)
if bad is not None:
    start=max([i for i in range(bad) if L[i].startswith("STEP ")] or [0])
    print("\n".join(l[:170] for l in L[start:] if l.startswith(("STEP","AT","DIAG","TOOK")) or "came=true," in l )[:9000])
P
run() { ARDIA_WEBKIT_NATIVE_PART=last perl -e 'alarm shift; exec @ARGV' 700 "$BIN" webkit_native --only=lost_the_copy > "$W/log" 2>&1; }
cargo test --locked -p ardia-app --test macos_harnesses --no-run --message-format=json > "$W/build" 2> "$W/err" || { tail -40 "$W/err"; exit 1; }
BIN=$(python3 -c 'import json,sys
for l in open(sys.argv[1]):
    try: d=json.loads(l)
    except ValueError: continue
    if d.get("executable") and d["target"]["name"]=="macos_harnesses": print(d["executable"])' "$W/build" | tail -1); echo "binary $BIN"
cd crates/ardia-app
for load in hidden awake; do [ $load = awake ] && export F6_AWAKE=1;
  [ $load = hidden ] && N=$(sysctl -n hw.ncpu) && for i in $(seq $N); do yes > /dev/null & done
  ok=0; no=0
  for i in $(seq 12); do if run; grep -E "^PRIORITY|^TOOK" "$W/log" | sed "s/^/$load /" | cut -c1-130 | head -12; ! grep -q "^FAIL" "$W/log"; then ok=$((ok+1)); else no=$((no+1)); echo "-- $load run $i FAILED"; true; fi; [ $i = 1 ] && { echo "-- $load run 1"; grep -E "^AT|^ok|^FAIL" "$W/log" | tail -12; }; done
  echo "RESULT six kinds of steps, $load: $ok passed, $no failed"
done
pkill yes; exit 0
