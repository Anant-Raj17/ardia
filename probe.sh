set -uo pipefail
parallel=$1 load=$2 minutes=$3; W=$(cd "$(mktemp -d)" && pwd -P); id=com.ardia.browser.loginprobe
sw_vers -productVersion | sed 's/^/PROOF macOS /'; sysctl -n hw.ncpu | sed 's/^/PROOF cores /'
. .agents/skills/release/scripts/lib/harness.sh 2>/dev/null
feed=${FEED:-https://github.com/ardia-browser/ardia/releases/latest/download/appcast.xml}; echo "PROOF feed $feed"
curl -fsSL --retry 3 "$feed" -o "$W/feed.xml" || exit 1
url=$(python3 -I - "$W/feed.xml" <<'P'
import sys, xml.etree.ElementTree as t
S="{http://www.andymatuschak.org/xml-namespaces/sparkle}"
for i in t.parse(sys.argv[1]).getroot().iterfind("channel/item"):
    e=i.find("enclosure"); v=i.findtext(S+"shortVersionString") or e.get(S+"shortVersionString")
    if v=="0.2.53-nightly.10": print(e.get("url")); break
P
); echo "PROOF old build $url"; [ -n "$url" ] || { grep -o 'shortVersionString>[^<]*' "$W/feed.xml" | head -8 | sed 's/^/PROOF /'; exit 1; }
curl -fsSL --retry 3 -o "$W/old.zip" "$url" && ditto -x -k "$W/old.zip" "$W/old" || exit 1
A=$(ls -d "$W/old"/*.app | head -1); codesign --verify --deep --strict "$A" && codesign -dvv "$A" 2>&1 | grep TeamIdentifier | sed 's/^/PROOF /'
for s in $(seq 0 $((parallel - 1))); do mkdir -p "$W/app$s"; ditto "$A" "$W/app$s/Ardia.app"; P="$W/app$s/Ardia.app/Contents/Info.plist"; /usr/libexec/PlistBuddy -c "Set :CFBundleIdentifier $id" "$P"
for k in SUFeedURL SUEnableAutomaticChecks SUAutomaticallyUpdate; do /usr/libexec/PlistBuddy -c "Delete :$k" "$P" 2>/dev/null; done; /usr/libexec/PlistBuddy -c "Add :SUEnableAutomaticChecks bool false" -c "Add :SUAutomaticallyUpdate bool false" "$P"; codesign --force --deep --sign - "$W/app$s/Ardia.app" 2>/dev/null; done
loads=(); for _ in $(seq 1 $load); do yes > /dev/null & loads+=($!); done
node probe.mjs "$W" $id $parallel $minutes; for p in ${loads[@]+"${loads[@]}"}; do kill $p; done; exit 0
