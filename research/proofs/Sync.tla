------------------------------ MODULE Sync ------------------------------
\* Three devices read offline and swap boxes in any order, including old ones.
EXTENDS Naturals, FiniteSets
Devices == 1..3
Edits == 3
VARIABLES done, far, stop, old, n
vars == <<done, far, stop, old, n>>
Max(a, b) == IF a > b THEN a ELSE b
\* A stop is <<count, device, page>>. The higher count wins and the device breaks ties.
Later(a, b) == IF a[1] > b[1] \/ (a[1] = b[1] /\ a[2] >= b[2]) THEN a ELSE b
Box(d) == [done |-> done[d], far |-> far[d], stop |-> stop[d]]
Init == /\ done = [d \in Devices |-> {}] /\ far = [d \in Devices |-> 0]
        /\ stop = [d \in Devices |-> <<0, 0, 0>>] /\ old = [d \in Devices |-> Box(d)] /\ n = 0
Read(d, p) == /\ n < Edits /\ n' = n + 1
              /\ far' = [far EXCEPT ![d] = Max(@, p)]
              /\ stop' = [stop EXCEPT ![d] = <<@[1] + 1, d, p>>]
              /\ done' = [done EXCEPT ![d] = IF p = 2 THEN @ \cup {1} ELSE @] /\ UNCHANGED old
Keep(d) == /\ old' = [old EXCEPT ![d] = Box(d)] /\ UNCHANGED <<done, far, stop, n>>
Take(e, b) == /\ done' = [done EXCEPT ![e] = @ \cup b.done] /\ far' = [far EXCEPT ![e] = Max(@, b.far)]
              /\ stop' = [stop EXCEPT ![e] = Later(@, b.stop)] /\ UNCHANGED <<old, n>>
Next == \E d, e \in Devices : Keep(d) \/ Take(e, Box(d)) \/ Take(e, old[d]) \/ \E p \in 1..2 : Read(d, p)
Spec == Init /\ [][Next]_vars /\ \A d, e \in Devices : WF_vars(Take(e, Box(d)))
NeverBack == [][\A d \in Devices : far'[d] >= far[d] /\ done[d] \subseteq done'[d]]_vars
Agree == <>[](\A d, e \in Devices : Box(d) = Box(e))
=========================================================================
