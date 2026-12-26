----------------------- MODULE Distribution -----------------------
\* A single edition. Withdrawal stops new offers after notice, not private reading.
\* Existing holders can restore redundant storage while the edition is listed.
EXTENDS Naturals, FiniteSets
CONSTANT Remember
Hosts == 1..3
VARIABLES stored, online, listed, withdrawn, informed, offered
vars == <<stored, online, listed, withdrawn, informed, offered>>
Init == /\ stored = {1} /\ online = Hosts /\ listed = FALSE
        /\ withdrawn = FALSE /\ informed = {} /\ offered = {}
Publish == /\ ~listed /\ ~withdrawn /\ Cardinality(stored \cap online) >= 2
           /\ listed' = TRUE /\ offered' = stored \cap online
           /\ UNCHANGED <<stored, online, withdrawn, informed>>
Replicate(h) == /\ h \in online \ stored /\ h \notin informed
                /\ IF listed \/ withdrawn THEN offered \cap online # {} ELSE 1 \in online
                /\ stored' = stored \cup {h}
                /\ offered' = IF listed \/ withdrawn THEN offered \cup {h} ELSE offered
                /\ UNCHANGED <<online, listed, withdrawn, informed>>
Withdraw == /\ listed /\ listed' = FALSE /\ withdrawn' = TRUE
            /\ UNCHANGED <<stored, online, informed, offered>>
Notice(h) == /\ withdrawn /\ h \in online
             /\ informed' = informed \cup {h} /\ offered' = offered \ {h}
             /\ UNCHANGED <<stored, online, listed, withdrawn>>
\* A delayed listing can arrive from a stale cache after the withdrawal notice.
Delayed(h) == /\ withdrawn /\ h \in online \cap stored
              /\ (~Remember \/ h \notin informed)
              /\ offered' = offered \cup {h}
              /\ UNCHANGED <<stored, online, listed, withdrawn, informed>>
Toggle(h) == /\ online' = IF h \in online THEN online \ {h} ELSE online \cup {h}
             /\ UNCHANGED <<stored, listed, withdrawn, informed, offered>>
Next == Publish \/ Withdraw \/ (\E h \in Hosts : Replicate(h) \/ Notice(h) \/ Delayed(h) \/ Toggle(h))
NoRevival == withdrawn => (~listed /\ informed \cap offered = {})
CopiesExist == offered \subseteq stored /\ 1 \in stored
Recoverable == (listed /\ Cardinality(online) >= 2) => offered \cap online # {}
===================================================================
