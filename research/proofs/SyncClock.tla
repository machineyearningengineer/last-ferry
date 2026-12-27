---------------------------- MODULE SyncClock ----------------------------
\* A device receives one fast record and edits a different chapter several
\* times within one millisecond. Another device later edits that chapter
\* offline. Receiving the fast record at any point must not decide the winner.
EXTENDS Naturals
CONSTANT Isolate
VARIABLES fast, chapter, local, peer
vars == <<fast, chapter, local, peer>>
Max(a,b) == IF a > b THEN a ELSE b
Init == /\ fast = 0 /\ chapter = 0 /\ local = 0 /\ peer = 0
Receive == /\ fast = 0 /\ fast' = 100 /\ UNCHANGED <<chapter, local, peer>>
Edit == /\ peer = 0 /\ local < 3
        /\ local' = local + 1
        /\ chapter' = Max(local', 1 + (IF Isolate THEN chapter ELSE Max(chapter,fast)))
        /\ UNCHANGED <<fast, peer>>
LaterEdit == /\ peer = 0 /\ local > 0 /\ peer' = 10 /\ UNCHANGED <<fast, chapter, local>>
Swap == /\ peer > 0 /\ chapter' = Max(chapter,peer) /\ peer' = chapter'
        /\ UNCHANGED <<fast, local>>
Next == Receive \/ Edit \/ LaterEdit \/ Swap
Spec == Init /\ [][Next]_vars
Isolated == peer = 0 \/ Max(chapter,peer) = 10
Advances == [][Edit => chapter' > chapter]_vars
==========================================================================
