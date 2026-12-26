#!/bin/sh
# Checks every model and proof in this folder, including the ones that are meant to fail.
# It needs Java 17 or newer, and Lean if you have it: set LEAN to the program. TLA+ is fetched once and checked.
# `check.sh 0/2` and `check.sh 1/2` do half the models each. Neighbours land in different halves, and the two slowest, Entry and Entry1, are neighbours.
set -eu; part=${1:-0/1}; of=${part#*/}; part=${part%/*}; [ "$part" -ge 0 ]; [ "$part" -lt "$of" ]; at=0
cd "$(dirname "$0")"
. ./tlc.sh; bad=0

for config in *.cfg; do
  at=$((at + 1)); [ $((at % of)) = "$part" ] || continue
  name=${config%.cfg}; model=$(echo "$name" | tr -d 0-9)
  if tlc -metadir "$work/$name" -config "$config" "$model.tla" >"$work/$name.log" 2>&1
  then ended=held; else ended=broke; fi
  want=held; rule=$(sed -n 's/^\\\* Meant to fail: \([A-Za-z]*\).*/\1/p' "$config")
  if [ -n "$rule" ]; then want=broke; grep -qE "(Invariant|Action property) $rule is violated" "$work/$name.log" || ended="broke in the wrong place"; fi
  states=$(sed -n 's/.*generated, \([0-9]*\) distinct.*/\1/p' "$work/$name.log" | tail -1)
  if [ "$ended" = "$want" ]; then echo "ok   $name $ended, as it should. $states states"; else bad=1; echo "FAIL $name $ended"; tail -40 "$work/$name.log"; fi
done

if [ "$part" != 0 ]; then echo "the Lean proofs are in part 0"
elif [ -n "${LEAN:-}" ]; then
  # A proof with a hole in it only gives a warning, so any words at all are a failure.
  for proof in *.lean; do
    said=$("$LEAN" "$proof" 2>&1) && [ -z "$(echo "$said" | grep -v 'axioms')" ] && ! echo "$said" | grep -q sorryAx && echo "ok   $proof" || { bad=1; echo "FAIL $proof"; echo "$said"; }
  done
else echo "skip the Lean proofs. Set LEAN to run them"; fi
exit $bad
