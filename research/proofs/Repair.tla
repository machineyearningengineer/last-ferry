--------------------------- MODULE Repair ---------------------------
EXTENDS Naturals, FiniteSets
Nodes == {"A","B","C","D"}
VARIABLES stored, failed, pending, withdrawn, seen
vars == <<stored, failed, pending, withdrawn, seen>>
Live == Nodes \ failed
Init == /\ stored = {"A","B","C"} /\ failed = {} /\ pending = {}
        /\ withdrawn = FALSE /\ seen = {}
Lose(n) == /\ failed = {} /\ n \in stored
           /\ failed' = {n} /\ stored' = stored \ {n}
           /\ pending' = pending \ {n}
           /\ UNCHANGED <<withdrawn,seen>>
Start(n) == /\ n \in Live \ (stored \cup seen \cup pending)
            /\ stored # {} /\ Cardinality(stored) < 3
            /\ pending' = pending \cup {n}
            /\ UNCHANGED <<stored,failed,withdrawn,seen>>
Finish(n) == /\ n \in pending
             /\ stored' = IF n \in seen THEN stored ELSE stored \cup {n}
             /\ pending' = pending \ {n}
             /\ UNCHANGED <<withdrawn,failed,seen>>
Withdraw == /\ ~withdrawn /\ withdrawn' = TRUE
            /\ UNCHANGED <<stored,failed,pending,seen>>
Learn(n) == /\ withdrawn /\ n \in Live \ seen
            /\ seen' = seen \cup {n} /\ stored' = stored \ {n}
            /\ UNCHANGED <<withdrawn,failed,pending>>
Next == Withdraw \/ (\E n \in Nodes : Lose(n) \/ Start(n) \/ Finish(n) \/ Learn(n))
Spec == Init /\ [][Next]_vars /\
        (\A n \in Nodes : WF_vars(Start(n)) /\ WF_vars(Finish(n)) /\ WF_vars(Learn(n)))
NoResurrection == stored \cap seen = {}
Readable == ~withdrawn => Cardinality(stored) >= 2
Restored == (<>[](~withdrawn)) => <>[](Cardinality(stored) = 3)
Retired == withdrawn ~> (stored = {} /\ pending = {} /\ seen = Live)
======================================================================
