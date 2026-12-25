#!/bin/bash
set -uo pipefail
side=$1; shift
say() { echo "PROOF| $*"; }
each() { sed "s/^/PROOF|   /"; }
[ "$side" = before ] && { sed -i.old '/^strip = true$/d' Cargo.toml; rm -f Cargo.toml.old; }
say "== $side: $(grep -A4 'profile.release' Cargo.toml | tr '\n' ' ')"
end=""; [ "${RUNNER_OS:-}" = Windows ] && end=.exe
build() {
  if [ "${RUNNER_OS:-}" = Linux ]; then tools/linux.sh; else rustup target add "$1" && cargo build --release --locked --bin postyframes --target "$1"; fi || { say "BUILD FAILED"; exit 1; }
}
mkdir -p out
cp examples/kite.html out/kite.html
cat > out/world.html <<'FILM'
<film width="320" height="320" fps="10"><scene duration="1s" style="padding: 0px"><world light="day" style="position: absolute; inset: 0px"><mesh shape="box" size="1 1 1" color="#c8421f"/></world></scene></film>
FILM
for t in "$@"; do
  build "$t"
  p=target/$t/release/postyframes$end
  say "-- $t, as shipped, $side"
  say "size: $(wc -c < $p | tr -d ' ') bytes, packed $(gzip -c $p | wc -c | tr -d ' ')"
  ls target/$t/release | grep -iE '^postyframes.*(pdb|dSYM)' | each
  case "${RUNNER_OS:-Darwin}" in
    macOS|Darwin) say "\$ codesign -dv"; codesign -dv $p 2>&1 | grep -v ^Executable | each; say "\$ codesign --verify --strict"; codesign --verify --strict --verbose $p 2>&1 | sed 's#.*/##' | each; say "names in the table: $(nm $p 2>/dev/null | wc -l | tr -d ' ')"; file $p | sed 's#.*/##' | each;;
    Linux) say "$(file -b $p | sed 's/BuildID[^,]*, //')"; say "names in the table: $(nm $p 2>/dev/null | wc -l)"; say "signature: Linux programs carry none";;
    Windows) powershell -NoProfile -Command "'Get-AuthenticodeSignature: ' + (Get-AuthenticodeSignature '$p').Status" | tr -d '\r' | each;;
  esac
  say "\$ postyframes --version"; $p --version 2>&1 | each; say "exit ${PIPESTATUS[0]}"
  (cd out; for f in kite world; do say "\$ postyframes render $f.html"; ../$p render $f.html -o $f.mp4 2>&1 | grep -E "of film|rror|stopped" | each; say "exit ${PIPESTATUS[0]}"; done; rm -rf .postyframes ./*.mp4)
  cp src/check.rs check.keep
  python3 - <<'PY' || python - <<'PY2'
s=open("src/check.rs",encoding="utf-8",newline="").read();a="pub fn check(film: &Film) -> Vec<Problem> {";assert s.count(a)==1
open("src/check.rs","w",encoding="utf-8",newline="").write(s.replace(a,a+' assert!(std::env::var_os("PF_PROOF").is_none(), "a crash made on purpose");'))
PY
s=open("src/check.rs",encoding="utf-8",newline="").read();a="pub fn check(film: &Film) -> Vec<Problem> {";assert s.count(a)==1
open("src/check.rs","w",encoding="utf-8",newline="").write(s.replace(a,a+' assert!(std::env::var_os("PF_PROOF").is_none(), "a crash made on purpose");'))
PY2
  build "$t"
  say "-- $t, $side, one line more that crashes: src/check.rs:$(grep -n 'a crash made on purpose' src/check.rs | cut -d: -f1)"
  say "\$ PF_PROOF=1 postyframes check kite.html"; PF_PROOF=1 $p check out/kite.html 2>&1 | tail -4 | each; say "exit ${PIPESTATUS[0]}"
  say "\$ the same with RUST_BACKTRACE=1"; PF_PROOF=1 RUST_BACKTRACE=1 $p check out/kite.html 2>&1 | head -40 | cut -c1-160 | each
  cp check.keep src/check.rs
done
if [ "${RUNNER_OS:-}" = Linux ]; then
  rustup target add wasm32-unknown-unknown && cargo build --release --locked --lib --target wasm32-unknown-unknown
  say "wasm: $(sha256sum < target/wasm32-unknown-unknown/release/postyframes_web.wasm | cut -c1-16) $(wc -c < target/wasm32-unknown-unknown/release/postyframes_web.wasm) bytes"
fi
exit 0
