set -uo pipefail
out=$PWD/target/repl-film; mkdir -p "$out" /tmp/n after; swiftc -O lab/drv.swift -o /tmp/drv & curl -sfL -o /tmp/n.zip https://github.com/ardia-browser/ardia/releases/download/v0.2.53/Ardia-0.2.53.zip && ditto -xk /tmp/n.zip /tmp/n; echo "cases release $?"; wait
tar -xzf "$(find "$AGENT_DOWNLOADS" -name artifact.tgz | head -1)" -C after; new=$(find "$PWD/after" -maxdepth 2 -name "*.app" | head -1); old=$(find /tmp/n -maxdepth 2 -name "*.app" | head -1); echo "cases apps $old $new"
defaults write -g NSUserDictionaryReplacementItems -array '{on=1;replace=omw;with="On my way!";}' '{on=1;replace=brb;with="be right back";}' '{on=1;replace=d;with="dinner";}'
for s in "before|$old" "after|$new"; do node lab/film.mjs "${s#*|}" "$out" "${s%%|*}" 2>&1 | cut -c1-600 | sed 's/^/cases /'; done; ls -la "$out"/*.mov | awk '{print "cases movie " $5 " " $9}'
exit 0
