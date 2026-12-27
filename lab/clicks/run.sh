#!/usr/bin/env bash
set -uo pipefail
app_run=$1; engine_run=$2; kinds=${3:-wayland x11}; here=$PWD/lab/clicks; R=$HOME/inputowner; sides="before after"; [ "$engine_run" != none ] || sides=before; mkdir -p "$R/app" "$R/out" proof /tmp/w
say() { echo "IO $SECONDS s: $*"; }
(scripts/linux/apt-install.sh sway xvfb openbox grim imagemagick xdotool gnome-keyring dbus-x11 libgtk-3-0t64 libnss3 libasound2t64 libgbm1 libxkbcommon0 zstd >/tmp/apt.log 2>&1 || { tail -20 /tmp/apt.log; exit 1; }) & apt=$!
(set -e; cd /tmp/w; f=ardia-cli-0.12.1-linux-x64.tar.gz; b=https://github.com/ardia-browser/plugins/releases/download/cli-v0.12.1
 curl -fsSLO --retry 3 "$b/$f"; curl -fsSLO --retry 3 "$b/$f.sha256"; [ "$(sha256sum $f | cut -d' ' -f1)" = "$(grep -oE '[0-9a-f]{64}' $f.sha256 | head -1)" ]; mkdir cli; tar -xzf $f -C cli --strip-components=1) & cli=$!
(packages/ardiacore/scripts/fetch-engine.sh --arch linux-x86_64 --nearest --deepen >/tmp/w/before-engine 2>/tmp/w/fetch.log; tail -4 /tmp/w/fetch.log) & eng=$!
D=$AGENT_DOWNLOADS; find "$D" -maxdepth 3 | head -20
mkdir -p /tmp/w/bins /tmp/w/after; zstd -dc "$(find "$D/$app_run" -name linux-bins.tar.zst | head -1)" | tar -x -C /tmp/w/bins; lib=$(find /tmp/w/bins -name libardia_app_host.so | head -1); say "app library $lib"
[ $engine_run = none ] || { a=$(find "$D/$engine_run" -name 'ArdiaCore-*linux-x64.tar.xz' | head -1); (cd "$(dirname "$a")" && sha256sum -c "$(basename "$a").sha256"); tar -xJf "$a" -C /tmp/w/after --strip-components=1; }
wait $apt || exit 1; wait $cli || exit 1; wait $eng; before=$(tail -1 /tmp/w/before-engine); say "engine before $before"
python3 scripts/linux/package.py --out "$before" --app-lib "$lib" --version 0.2.54 --no-ubo-seed --allow-host-glibc --stage-only /tmp/w/s-before 2>&1 | tail -3 & p1=$!
[ $engine_run = none ] || python3 scripts/linux/package.py --out /tmp/w/after --app-lib "$lib" --version 0.2.54 --no-ubo-seed --allow-host-glibc --stage-only /tmp/w/s-after 2>&1 | tail -3 & p2=$!
wait $p1; wait $p2
for s in $sides; do x=$(find /tmp/w/s-$s -path '*bin/ardia' | head -1); say "$s app $x"; [ -n "$x" ] || exit 1; ln -s "$(dirname "$(dirname "$x")")" "$R/app/$s"; done
node -e 'import(process.cwd()+"/scripts/linux/smoke-gpui.mjs").then(m=>m.seedSession(process.argv[1]))' "$R"
sed -i 's/app="base"/app=None/; s/self.app, self.film = app, film/self.app, self.film = app or name.split("-")[0], film/' "$here/lab.py"
bin=$(find /tmp/w/cli -path '*bin/ardia' | head -1); say "command line $("$bin" --version 2>&1 | head -1)"
for k in $kinds; do for s in $sides; do echo "IO ===== $k, engine $s"; (cd "$here" && "$OLDPWD/scripts/linux/keyring-session" timeout -k 20 150 python3 clicks.py $k $s "$bin" 2>&1 | grep -a -E '^IO|Error|Traceback' | cut -c1-900); done; done
for d in "$R"/out/*; do n=$(basename "$d"); cp "$d/result.json" "proof/$n.json" 2>/dev/null; for g in "$d"/*.png; do cp "$g" "proof/$n-$(basename "$g")" 2>/dev/null; done; tail -c 80000 "$d/ardia.log" > "proof/$n.log"; done
ls -la proof; for k in $kinds; do for s in $sides; do echo "== $s-$k"; cat proof/$s-$k.json; done; done
