# Recovering a chapter after whole providers fail

[Redundancy.tla](proofs/Redundancy.tla) checks one proposed layout.
A chapter has 120 pieces. Six providers each hold 20 distinct pieces.
Any 40 valid pieces suffice. Each fetch supplies a whole bundle.
The reader verifies the pieces against a trusted signed manifest before
counting them. A second copy of the same bundle contributes nothing.

## Results

TLC checked **22,301 distinct states** with [up to four failures](proofs/Redundancy.cfg).
A failure either removes a provider or makes its bundle unusable. Failures
can happen during collection, after decoding or after a provider is replaced.
An already verified local bundle stays valid if its provider later fails.

- At least 40 good pieces remain on providers even without a local cache.
- A successful recovery uses two distinct, verified bundles.
- Assuming enabled work eventually runs, the reader eventually recovers
  the chapter and replaces every failed slot on fresh storage.

The last claim uses weak fairness for collection, decoding and rebuilding.
It assumes enough replacement capacity, a reader that stays up, and at
most four failures **in total**, including failures of replacements.
It gives no time bound. It does not cover unbounded churn.

## What broke when the rules changed

These are two actual TLC traces. Provider numbers and event order can differ
between runs. The proof runner requires each control to violate its named
invariant.

1. [Skip verification](proofs/Redundancy2.cfg). Provider 2 becomes damaged.
   The reader accepts its 20 pieces, then fetches the 20 good pieces from
   provider 1. Decoding starts with only 20 valid pieces. The outcome is
   incorrect, violating `Verified`, even though five healthy providers exist.
2. [Allow a fifth failure](proofs/Redundancy3.cfg). Providers 1, 2 and 3
   disappear, provider 4 becomes damaged, then provider 5 disappears. Before
   the first fetch, provider 6 alone holds 20 good pieces. This violates
   `CanRecover`.

## Repeat locally

With Java 17 or newer, the existing `research/proofs/check.sh` discovers
all three configurations automatically. To check just these three from
the repository root using the same pinned TLC release, run

```sh
set -e
cd research/proofs
. ./tlc.sh
tlc -metadir "$work/Redundancy" -config Redundancy.cfg Redundancy.tla
for control in Redundancy2 Redundancy3; do
  if tlc -metadir "$work/$control" -config "$control.cfg" Redundancy.tla >"$work/$control.log" 2>&1
  then exit 1
  fi
  rule=Verified
  if [ "$control" = Redundancy3 ]; then rule=CanRecover; fi
  grep "Invariant $rule is violated" "$work/$control.log"
done
```

## What this leaves open

TLC models verification as an exact predicate and assumes that 40 distinct
good pieces decode correctly. It does not prove the codec, signatures,
manifest availability or an implementation. The [separate byte-level
experiment](shards-providers.md) exercises the actual prototype decoder
and shows why uneven placement can fail with only four providers offline.
A live provider outage and automatic repair on a deployed network remain
untested.
