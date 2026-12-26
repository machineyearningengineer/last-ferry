----------------------------- MODULE MendTrace -----------------------------
\* Each story fixes the damage, what the dock saw, and the disk and command result on exit.
EXTENDS Mend, Stories, TLC, Sequences
VARIABLES story, i
all == <<vars, story, i>>
Steps == Stories[story].steps
Now == Steps[i]
Saw(what) == i <= Len(Steps) /\ Now.saw = what /\ i' = i + 1 /\ UNCHANGED story
Changed == Saw("edit") /\ Edit
Good == Saw("good") /\ Receive(Now.page)
Bad == Saw("bad") /\ Now.page \in missing /\ Stop("left")
Killed == Saw("kill") /\ Now.page \in missing /\ Stop("killed")
Finished == /\ Saw("exit") /\ result # "working" /\ Now.result = result /\ Now.disk = disk
            /\ Now.fetched = (IF result = "mended" THEN Cardinality(damaged) ELSE 0)
            /\ UNCHANGED vars
Start == Init /\ story \in 1..Len(Stories) /\ damaged = Stories[story].damage /\ i = 1
Tell == Start /\ [][Changed \/ Good \/ Bad \/ Killed \/ Finished \/ (Settle /\ UNCHANGED <<story, i>>)]_all
Explained == i <= Len(Steps) \/ PrintT(<<"explained", story>>)
============================================================================
