------------------------------ MODULE Trace ------------------------------
\* Did the real program do something Copy.tla allows? ferry/trace.mjs copies a chapter with the real program and writes down
\* what the other ferries saw: who was asked for what and from where, what they sent, and when the program was killed. What
\* happened inside isn't written down, so TLC has to find steps that explain it. It says which stories it could explain.
EXTENDS Copy, Stories, TLC
VARIABLES story, i, owed
all == <<vars, story, i, owed>>
Every == 1..5
Shown(f) == IF f = "passer" THEN Stories[story].passer ELSE Every
Many == 1000
Steps == Stories[story].steps
Now == Steps[i]
Saw(what) == i <= Len(Steps) /\ Now.saw = what /\ i' = i + 1 /\ UNCHANGED story
\* The same ferry is asked again for the same page, either because the line dropped, or because the halves came from two
\* people and didn't fit.
Asked == /\ Saw("ask") /\ Len(part[Now.page]) = Now.from
         /\ \/ Ask(Now.page, Now.who) /\ UNCHANGED owed
            \/ Now.page \in owed /\ job[Now.page] = Now.who /\ owed' = owed \ {Now.page} /\ UNCHANGED vars
Sent == Saw("sent") /\ job[Now.page] = Now.who /\ Now.page \notin owed /\ Send(Now.page) /\ UNCHANGED owed
Hung == /\ Saw("hung") /\ job[Now.page] = Now.who
        /\ \/ Drop(Now.page) /\ UNCHANGED owed
           \/ owed' = owed \cup {Now.page} /\ UNCHANGED vars
Killed == Saw("killed") /\ Crash /\ owed' = {}
Rotted == Saw("rotted") /\ Rot(Now.page) /\ UNCHANGED owed
Finished == Saw("finished") /\ whole = "right" /\ UNCHANGED <<vars, owed>>
Inside == /\ UNCHANGED <<story, i>>
          /\ \/ Settle /\ UNCHANGED owed
             \/ \E p \in Pages \ owed : Good(p) /\ UNCHANGED owed
             \/ \E p \in Pages \ owed : Bad(p) /\ owed' = IF job'[p] = None THEN owed ELSE owed \cup {p}
Start == Init /\ story \in 1..Len(Stories) /\ i = 1 /\ owed = {}
Tell == Start /\ [][Asked \/ Sent \/ Hung \/ Killed \/ Rotted \/ Finished \/ Inside]_all
Explained == i <= Len(Steps) \/ PrintT(<<"explained", story>>)
=========================================================================
