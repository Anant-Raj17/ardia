# shellcheck shell=bash
without_root() {
  ROOT="$1/" LC_ALL=C awk 'index($0, ENVIRON["ROOT"]) == 1 { $0 = substr($0, length(ENVIRON["ROOT"]) + 1) } { print }'
}

crate_edition() {
  local folder edition
  folder="$(dirname -- "$1")"
  while :; do
    if [ -f "$folder/Cargo.toml" ]; then
      edition="$(awk '
        /^[ \t]*\[/ {
          crate = /^[ \t]*\[[ \t]*package[ \t]*\]/
          shared = /^[ \t]*\[[ \t]*workspace[ \t]*\.[ \t]*package[ \t]*\]/
          if (crate) named = 1
        }
        (crate || shared) && /^[ \t]*edition[ \t]*[.=]/ {
          if (match($0, /=[ \t]*["\047][0-9]+["\047]/)) {
            found = substr($0, RSTART, RLENGTH)
            gsub(/[^0-9]/, "", found)
          } else inherited = 1
        }
        END { if (found) print found; else if (named && !inherited) print 2015 }
      ' <"$folder/Cargo.toml")"
      if [ -n "$edition" ]; then echo "$edition"; return 0; fi
    fi
    [ "$folder" != . ] || break
    folder="$(dirname -- "$folder")"
  done
  echo 2015
}

check_format() {
  local edition="$1" root scratch file status=0
  shift
  root="$(pwd -P)"
  scratch="$(mktemp -d "${TMPDIR:-/tmp}/rust-fmt.XXXXXX")"
  cargo fmt --check -- --verbose >"$scratch/log" 2>&1 || status=1
  grep -Ev '^(Formatting|Spent|Using rustfmt config file) ' "$scratch/log" || true
  sed -n 's/^Formatting //p' "$scratch/log" | without_root "$root" | sed -e :up -e 's|[^/][^/]*/\.\./||' -e 't up' >"$scratch/reached"
  git ls-files -z --cached --others --exclude-standard -- "$@" | REACHED="$scratch/reached" perl -0ne '
    BEGIN { local $/ = "\n"; open my $in, "<", $ENV{REACHED} or die "$!\n"; while (<$in>) { chomp; $seen{$_} = 1 } }
    chomp; print "$_\0" unless $seen{$_}++;
  ' >"$scratch/unreached" || status=1
  while IFS= read -r -d '' file; do
    if [ -f "$file" ]; then
      cat <"$file" >"$scratch/source"
    elif [[ "$(git --literal-pathspecs ls-files -t -- "$file")" == "S "* ]]; then
      git cat-file blob ":./$file" >"$scratch/source"
    else
      continue
    fi
    rustfmt --edition "${edition:-$(crate_edition "$file")}" --check <"$scratch/source" >"$scratch/diff" 2>&1 || echo "rustfmt failed on $file" >>"$scratch/diff"
    [ -s "$scratch/diff" ] || continue
    SHOWN="$root/$file" awk '{ at = index($0, "<stdin>"); if (at) $0 = substr($0, 1, at - 1) ENVIRON["SHOWN"] substr($0, at + 7); print }' "$scratch/diff"
    status=1
  done <"$scratch/unreached"
  rm -rf "$scratch"
  return $status
}
