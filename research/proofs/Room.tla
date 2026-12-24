------------------------------ MODULE Room ------------------------------
\* Making room: a device deletes a chapter because another one has it. engine/src/room.rs does this. If two of them ask each
\* other at the same moment, both hear yes. So a device first says it doesn't have the chapter any more, and only then asks.
EXTENDS Naturals, FiniteSets
CONSTANT Careful \* whether it says so before it asks
Devices == 1..4
VARIABLES has, leaving, trusts
vars == <<has, leaving, trusts>>
Nobody == 0
Init == has \in (SUBSET Devices) \ {{}} /\ leaving = {} /\ trusts = [d \in Devices |-> Nobody]
Says(d) == d \in has /\ (Careful => d \notin leaving)
Leave(d) == /\ d \in has \ leaving /\ leaving' = leaving \cup {d} /\ UNCHANGED <<has, trusts>>
Ask(d, e) == /\ d \in leaving /\ trusts[d] = Nobody /\ d # e /\ Says(e) /\ trusts' = [trusts EXCEPT ![d] = e] /\ UNCHANGED <<has, leaving>>
\* It can also change its mind, because nobody said yes or the plug was pulled.
Stay(d) == /\ d \in leaving /\ leaving' = leaving \ {d} /\ trusts' = [trusts EXCEPT ![d] = Nobody] /\ UNCHANGED has
Delete(d) == /\ d \in leaving /\ trusts[d] # Nobody
             /\ has' = has \ {d} /\ leaving' = leaving \ {d} /\ trusts' = [trusts EXCEPT ![d] = Nobody]
\* Opening it brings it back from anybody who has it.
Open(d) == /\ d \notin has /\ has # {} /\ has' = has \cup {d} /\ UNCHANGED <<leaving, trusts>>
Next == \E d \in Devices : Leave(d) \/ Stay(d) \/ Delete(d) \/ Open(d) \/ \E e \in Devices : Ask(d, e)
Spec == Init /\ [][Next]_vars
\* However many devices make room at once, one of them still has it.
Kept == has # {}
=========================================================================
