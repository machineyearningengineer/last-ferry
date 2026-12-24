------------------------------ MODULE Copy ------------------------------
\* Copying one release from a crowd, as core/src/crowd.rs and engine/src/crowd.rs do it. Lines drop, the program is killed,
\* a page rots on the disk, and somebody lies. Each page is two halves, and the halves can come from different ferries.
EXTENDS Naturals, Sequences, FiniteSets
CONSTANT Careful    \* Whether a page made of two people's halves is fetched again before anybody is blamed
Pages == {1, 2}
Ferries == {"keeper", "passer", "liar"}
Has(f) == IF f = "passer" THEN {1} ELSE Pages     \* The liar says it has everything
Troubles == 3
None == "none"
VARIABLES part, alone, job, kept, whole, over, up, paused, n
vars == <<part, alone, job, kept, whole, over, up, paused, n>>
\* On the disk: part, kept, whole, paused. In memory, so gone after a crash: job, alone, over.
Init == /\ part = [p \in Pages |-> <<>>] /\ alone = [p \in Pages |-> FALSE] /\ job = [p \in Pages |-> None]
        /\ kept = [p \in Pages |-> "no"] /\ whole = "no" /\ over = {} /\ up = Ferries /\ paused = FALSE /\ n = 0
Trouble == n < Troubles /\ n' = n + 1 /\ whole = "no"
Ask(p, f) == /\ job[p] = None /\ kept[p] = "no" /\ ~paused /\ f \in up \ over /\ p \in Has(f)
             /\ job' = [job EXCEPT ![p] = f] /\ alone' = [alone EXCEPT ![p] = part[p] = <<>>]
             /\ UNCHANGED <<part, kept, whole, over, up, paused, n>>
Send(p) == /\ job[p] \in up /\ Len(part[p]) < 2
           /\ part' = [part EXCEPT ![p] = Append(@, IF job[p] = "liar" THEN "wrong" ELSE "right")]
           /\ UNCHANGED <<alone, job, kept, whole, over, up, paused, n>>
\* All of it is here, so its fingerprint can be checked.
Good(p) == /\ job[p] # None /\ part[p] = <<"right", "right">>
           /\ kept' = [kept EXCEPT ![p] = "right"] /\ part' = [part EXCEPT ![p] = <<>>] /\ job' = [job EXCEPT ![p] = None]
           /\ UNCHANGED <<alone, whole, over, up, paused, n>>
Bad(p) == /\ job[p] # None /\ Len(part[p]) = 2 /\ part[p] # <<"right", "right">> /\ part' = [part EXCEPT ![p] = <<>>]
          /\ IF alone[p] \/ ~Careful
             THEN over' = over \cup {job[p]} /\ job' = [job EXCEPT ![p] = None] /\ UNCHANGED alone
             ELSE alone' = [alone EXCEPT ![p] = TRUE] /\ UNCHANGED <<over, job>>
          /\ UNCHANGED <<kept, whole, up, paused, n>>
\* Every page is read back and checked before the file gets its name. If one is wrong, it's asked for in a new round, and
\* everybody gets another chance.
Settle == /\ whole = "no" /\ \A p \in Pages : kept[p] # "no"
          /\ IF \A p \in Pages : kept[p] = "right" THEN whole' = "right" /\ UNCHANGED <<kept, over>>
             ELSE kept' = [p \in Pages |-> IF kept[p] = "right" THEN "right" ELSE "no"] /\ over' = {} /\ UNCHANGED whole
          /\ UNCHANGED <<part, alone, job, up, paused, n>>
Drop(p) == /\ Trouble /\ job[p] # None /\ job' = [job EXCEPT ![p] = None]
           /\ UNCHANGED <<part, alone, kept, whole, over, up, paused>>
\* The last bytes of any page may not have reached the disk.
Crash == /\ Trouble /\ job' = [p \in Pages |-> None] /\ alone' = [p \in Pages |-> FALSE] /\ over' = {}
         /\ \E k \in [Pages -> 0..2] : part' = [p \in Pages |-> SubSeq(part[p], 1, IF k[p] > Len(part[p]) THEN Len(part[p]) ELSE k[p])]
         /\ UNCHANGED <<kept, whole, up, paused>>
Rot(p) == /\ Trouble /\ kept[p] = "right" /\ kept' = [kept EXCEPT ![p] = "wrong"]
          /\ UNCHANGED <<part, alone, job, whole, over, up, paused>>
\* Pausing stops every line at the byte it has reached.
Pause == /\ Trouble /\ ~paused /\ paused' = TRUE /\ job' = [p \in Pages |-> None]
         /\ UNCHANGED <<part, alone, kept, whole, over, up>>
Resume == paused /\ paused' = FALSE /\ UNCHANGED <<part, alone, job, kept, whole, over, up, n>>
\* Anybody can go dark for good, except one ferry that keeps everything.
Leave(f) == /\ f \in up \ {"keeper"} /\ up' = up \ {f} /\ job' = [p \in Pages |-> IF job[p] = f THEN None ELSE job[p]]
            /\ UNCHANGED <<part, alone, kept, whole, over, paused, n>>
Work(p) == Good(p) \/ Bad(p) \/ Send(p) \/ \E f \in Ferries : Ask(p, f)
Next == Settle \/ Crash \/ Pause \/ Resume \/ (\E p \in Pages : Work(p) \/ Drop(p) \/ Rot(p)) \/ \E f \in Ferries : Leave(f)
Spec == Init /\ [][Next]_vars /\ WF_vars(Settle) /\ WF_vars(Resume) /\ \A p \in Pages : WF_vars(Work(p))
\* A finished file is exactly what was published.
OnlyRight == whole = "right" => \A p \in Pages : kept[p] = "right"
\* Nobody honest is ever blamed for somebody else's half.
FairBlame == over \subseteq {"liar"}
\* One page is never asked of two ferries, or asked for again while it's here.
AskedOnce == \A p \in Pages : job[p] # None => kept[p] = "no"
\* Whatever happens, while one ferry keeps it, it arrives.
Arrives == <>(whole = "right")
=========================================================================
