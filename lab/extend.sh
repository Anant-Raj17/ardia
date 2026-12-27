#!/usr/bin/env bash
mkdir -p proof
for p in linux mac; do python3 scripts/engine/series-base-pack.py extend --platform $p --check-only >proof/$p.out 2>proof/$p.err; echo "== $p exit $?"; echo "-- why"; cat proof/$p.err; echo "-- files"; grep viz proof/$p.out; done
