------------------------------ MODULE Room ------------------------------
\* Making room: a device deletes a chapter because another one has it. engine/src/room.rs does this. If two of them ask each
\* other at the same moment, both hear yes. So a device first says it doesn't have the chapter any more, and only then asks.
\* What stays behind for a cover can be every page, if there's only one. It's thrown away later, so it mustn't count.
\* This is about one chapter, and devices that each have their own folder. engine/src/alone.rs looks for the ones that don't.
EXTENDS Naturals, FiniteSets
CONSTANTS Careful, \* whether it says so before it asks
          Finished \* whether only a finished chapter counts
Devices == 1..4
VARIABLES has, leaving, trusts, kept \* `kept` is who has only the pages that stayed behind
vars == <<has, leaving, trusts, kept>>
Nobody == 0
Init == has \in (SUBSET Devices) \ {{}} /\ leaving = {} /\ trusts = [d \in Devices |-> Nobody] /\ kept = {}
Says(d) == (d \in has \/ (d \in kept /\ ~Finished)) /\ (Careful => d \notin leaving)
Leave(d) == /\ d \in has \ leaving /\ leaving' = leaving \cup {d} /\ UNCHANGED <<has, trusts, kept>>
Ask(d, e) == /\ d \in leaving /\ trusts[d] = Nobody /\ d # e /\ Says(e) /\ trusts' = [trusts EXCEPT ![d] = e] /\ UNCHANGED <<has, leaving, kept>>
\* It can also change its mind, because nobody said yes or the plug was pulled.
Stay(d) == /\ d \in leaving /\ leaving' = leaving \ {d} /\ trusts' = [trusts EXCEPT ![d] = Nobody] /\ UNCHANGED <<has, kept>>
Delete(d) == /\ d \in leaving /\ trusts[d] # Nobody
             /\ has' = has \ {d} /\ leaving' = leaving \ {d} /\ trusts' = [trusts EXCEPT ![d] = Nobody] /\ kept' = kept \cup {d}
\* Nobody lists it any more, or you don't want it after all.
Toss(d) == /\ d \in kept /\ kept' = kept \ {d} /\ UNCHANGED <<has, leaving, trusts>>
\* Opening it brings it back from anybody who has it.
Open(d) == /\ d \notin has /\ has # {} /\ has' = has \cup {d} /\ kept' = kept \ {d} /\ UNCHANGED <<leaving, trusts>>
Next == \E d \in Devices : Leave(d) \/ Stay(d) \/ Delete(d) \/ Toss(d) \/ Open(d) \/ \E e \in Devices : Ask(d, e)
Spec == Init /\ [][Next]_vars
\* However many devices make room at once, one of them still has it.
Kept == has # {}
=========================================================================
