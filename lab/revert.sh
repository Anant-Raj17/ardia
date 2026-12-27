set -uo pipefail; bad=0
t() { git diff --quiet -- crates && { echo "cases $1 changed nothing"; bad=1; return; }; cargo test --locked -p ardia-ui --lib -- "$2" > out.txt 2>&1; echo "cases $1: $(grep '^test result' out.txt || grep -m3 '^error' out.txt)"; grep -E "panicked at" -A3 out.txt | head -4 | cut -c1-160 | sed 's/^/cases   /'; grep -q '^test result: FAILED' out.txt || bad=1; git checkout -q -- crates; }
P=crates/ardia-ui/src
sed -i 's/self.replace_word_at(space, cx);//' $P/omnibox/mod.rs; t "bar never replaces" tests::text_replacements
sed -i '/replacing_words_when_asked()$/d' $P/omnibox/mod.rs; t "replacement before site search" tests::text_replacements
sed -i 's/exact_fields::keep_words(&sheet, &made, cx);//' $P/settings/subpages.rs; t "sheets not exact" text_replacements_reach
sed -i 's/TextInput::exact("example.com", cx)/TextInput::new("example.com", cx)/' $P/settings/mod.rs; t "site field not exact" text_replacements_reach
sed -i "s/trim_end_matches(CLOSES)/split(|c: char| CLOSES.contains(\&c)).next().unwrap_or_default()/" $P/primitives/text_input/replacements.rs; t "addresses replaced" text_replace
exit $bad
