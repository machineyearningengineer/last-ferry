#!/bin/sh
# Checks every model and proof in this folder, including the ones that are meant to fail.
# It needs Java 17 or newer, and Lean if you have it: set LEAN to the program. TLA+ is fetched once and checked.
set -eu
cd "$(dirname "$0")"
work=${WORK:-$(mktemp -d)}; jar="$work/tla2tools.jar"; bad=0
[ -f "$jar" ] || curl -sSfLo "$jar" https://github.com/tlaplus/tlaplus/releases/download/v1.7.4/tla2tools.jar
echo "936a262061c914694dfd669a543be24573c45d5aa0ff20a8b96b23d01e050e88  $jar" | shasum -a 256 -c - >/dev/null

for config in *.cfg; do
  name=${config%.cfg}; model=$(echo "$name" | tr -d 0-9)
  if ${JAVA:-java} -XX:+UseParallelGC -cp "$jar" tlc2.TLC -workers auto -metadir "$work/$name" -config "$config" "$model.tla" >"$work/$name.log" 2>&1
  then ended=held; else ended=broke; fi
  want=held; rule=$(sed -n 's/^\\\* Meant to fail: \([A-Za-z]*\).*/\1/p' "$config")
  if [ -n "$rule" ]; then want=broke; grep -q "Invariant $rule is violated" "$work/$name.log" || ended="broke in the wrong place"; fi
  states=$(sed -n 's/.*generated, \([0-9]*\) distinct.*/\1/p' "$work/$name.log" | tail -1)
  if [ "$ended" = "$want" ]; then echo "ok   $name $ended, as it should. $states states"; else bad=1; echo "FAIL $name $ended"; tail -40 "$work/$name.log"; fi
done

if [ -n "${LEAN:-}" ]; then
  # A proof with a hole in it only gives a warning, so any words at all are a failure.
  for proof in *.lean; do
    said=$("$LEAN" "$proof" 2>&1) && [ -z "$(echo "$said" | grep -v 'axioms')" ] && ! echo "$said" | grep -q sorryAx && echo "ok   $proof" || { bad=1; echo "FAIL $proof"; echo "$said"; }
  done
else echo "skip the Lean proofs. Set LEAN to run them"; fi
exit $bad
