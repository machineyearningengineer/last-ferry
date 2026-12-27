------------------------- MODULE Redundancy -------------------------
\* One chapter, six providers. Each owns a different bundle of twenty
\* pieces. Each valid bundle counts once, including after replacement.
EXTENDS Naturals, FiniteSets
CONSTANTS Budget, Verify
Hosts == 1..6
Pieces(s) == 20 * Cardinality(s)
Enough(s) == Pieces(s) >= 40
VARIABLES lost, damaged, failures, good, bad, outcome
vars == <<lost, damaged, failures, good, bad, outcome>>
Healthy == Hosts \ (lost \cup damaged)
Init == /\ lost = {} /\ damaged = {} /\ failures = 0
        /\ good = {} /\ bad = {} /\ outcome = "waiting"

\* A whole provider vanishes or starts supplying damaged bytes.
\* A previously verified local copy survives the loss of its provider.
Fail(h) == /\ failures < Budget /\ h \in Healthy
           /\ failures' = failures + 1
           /\ \/ /\ lost' = lost \cup {h} /\ UNCHANGED damaged
              \/ /\ damaged' = damaged \cup {h} /\ UNCHANGED lost
           /\ UNCHANGED <<good, bad, outcome>>

\* The signature-checked manifest is the reference. Neither duplicates
\* nor a second copy of the same bundle advance the threshold.
Fetch(h) == /\ outcome = "waiting" /\ h \notin good \cup bad
            /\ \/ /\ h \in Healthy
                  /\ good' = good \cup {h} /\ UNCHANGED bad
               \/ /\ h \in damaged /\ ~Verify
                  /\ bad' = bad \cup {h} /\ UNCHANGED good
            /\ UNCHANGED <<lost, damaged, failures, outcome>>

\* Stop after two bundles. A request in excess of the threshold is
\* unnecessary. The first two verified bundles already suffice.
Collect == ~Enough(good \cup bad) /\ (\E h \in Hosts : Fetch(h))
Decode == /\ outcome = "waiting" /\ Enough(good \cup bad)
          /\ outcome' = IF Enough(good) THEN "exact" ELSE "incorrect"
          /\ UNCHANGED <<lost, damaged, failures, good, bad>>

\* Reconstruct a failed provider's original slot on fresh storage.
\* Even a replacement can fail within the total failure budget.
Rebuild == /\ outcome = "exact"
           /\ \E h \in lost \cup damaged :
                 /\ lost' = lost \ {h}
                 /\ damaged' = damaged \ {h}
           /\ UNCHANGED <<failures, good, bad, outcome>>

Next == (\E h \in Hosts : Fail(h)) \/ Collect \/ Decode \/ Rebuild
Spec == Init /\ [][Next]_vars /\ WF_vars(Collect) /\ WF_vars(Decode) /\ WF_vars(Rebuild)

CanRecover == Enough(Healthy)
Verified == outcome # "incorrect"
Distinct == good \cap bad = {} /\ Pieces(good \cup bad) <= 40
Restored == <>[](outcome = "exact" /\ Healthy = Hosts)
====================================================================
