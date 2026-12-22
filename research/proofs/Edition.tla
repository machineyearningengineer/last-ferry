----------------------- MODULE Edition -----------------------
EXTENDS Naturals, FiniteSets
Nodes == {"A","B","C"}
VARIABLES copies, up, head, pin, pages
vars == <<copies, up, head, pin, pages>>
Init == /\ copies = [n \in Nodes |-> {}]
        /\ up = Nodes /\ head = 0 /\ pin = 0 /\ pages = {}
Stage(n) == /\ n \in up /\ head < 2
            /\ copies' = [copies EXCEPT ![n] = @ \cup {head+1}]
            /\ UNCHANGED <<up,head,pin,pages>>
Holders(v) == {n \in Nodes : v \in copies[n]}
Publish == /\ head < 2 /\ Cardinality(Holders(head+1) \cap up) >= 2
           /\ head' = head+1 /\ UNCHANGED <<copies,up,pin,pages>>
Toggle(n) == /\ up' = IF n \in up THEN up \ {n} ELSE up \cup {n}
             /\ UNCHANGED <<copies,head,pin,pages>>
Open == /\ head > 0 /\ pin' = head /\ pages' = {}
        /\ UNCHANGED <<copies,up,head>>
Read == /\ pin > 0 /\ Holders(pin) \cap up # {}
        /\ pages' = pages \cup {pin}
        /\ UNCHANGED <<copies,up,head,pin>>
Next == Publish \/ Open \/ Read \/ (\E n \in Nodes : Stage(n) \/ Toggle(n))
Consistent == pages \subseteq {pin} /\ pin <= head
Survives == \A v \in 1..head : Cardinality(up) >= 2 => Holders(v) \cap up # {}
=============================================================
