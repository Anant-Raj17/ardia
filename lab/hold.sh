#!/usr/bin/env bash
F=engine/ardiacore-linux/src/ardia/linux/ac_linux_app_host.cc; cd engine/ardiacore-linux/tests; F=../src/ardia/linux/ac_linux_app_host.cc
t() { python3 -m unittest test_cli_hold_draws test_app_host.LinuxAppHostTests.test_gpui_peek_channel_lifecycle_across_attach_replace_and_detach 2>&1 | grep -E "Assertion.*failed|error:|^(OK|FAILED|Ran|FAIL)|AssertionError" | cut -c1-260; }
echo "== as is"; time t; cp $F /tmp/k
m() { python3 - "$F" "$2" "$3" <<'E'
import sys
p,a,b=sys.argv[1:]; s=open(p).read(); assert s.count(a)==1,(s.count(a),a); open(p,'w').write(s.replace(a,b))
E
echo "== $1"; t; cp /tmp/k $F; }
m "old Wayland hide returns early" $'      HideWaylandPage(browser, !hosted.app_owned_placement || reparent_to_root);\n    } else' $'      HideWaylandPage(browser, !hosted.app_owned_placement || reparent_to_root);\n      return;\n    } else'
m "no sync after a tab closed or moved away" $'              base::Unretained(this)));\n      SyncCliHoldOf(browser);' $'              base::Unretained(this)));'
m "no sync after a page was replaced" $'replace->new_contents);\n      SyncCliHoldOf(browser);' $'replace->new_contents);'
m "never paused at the end" $'    } else if (hosted.app_owned_placement) {\n      page->SetPagePaused(true);' $'    } else if (false) {\n      page->SetPagePaused(true);'
m "stays drawn at the end" 'if (std::exchange(hosted.drawn_for_cli_hold, false)) {' 'if (false) {'
