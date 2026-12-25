------------------------------ MODULE Trace ------------------------------
\* Did the real program do something Copy.tla allows? ferry/trace.mjs copies a chapter with the real program and writes down
\* what the other ferries saw: who was asked for what and from where, what they sent, and when the program was killed. What
\* happened inside isn't written down, so TLC has to find steps that explain it. It says which stories it could explain.
EXTENDS Copy, Stories, TLC
VARIABLES story, i, owed, sent
all == <<vars, story, i, owed, sent>>
Every == 1..5
Shown(f) == IF f = "passer" THEN Stories[story].passer ELSE Every
Many == 1000
Steps == Stories[story].steps
Now == Steps[i]
Saw(what) == i <= Len(Steps) /\ Now.saw = what /\ i' = i + 1 /\ UNCHANGED story
\* A page is given to somebody at once, but their question can take a while to get there. By then the liar may have been found
\* out over another page. `sent` is what's on its way to it. That it's never picked after that is a rule in core/laws/crowd.rs.
Coming(p) == \E k \in i..Len(Steps) : /\ Steps[k].saw = "ask" /\ Steps[k].page = p /\ Steps[k].who = "liar"
  /\ \A m \in i..k - 1 : Steps[m].saw # "killed" /\ ~(Steps[m].saw = "ask" /\ Steps[m].page = p)
Leaves == \E p \in Pages \ sent : Ask(p, "liar") /\ Coming(p) /\ sent' = sent \cup {p} /\ UNCHANGED <<story, i, owed>>
\* The same ferry is asked again for the same page, either because the line dropped, or because the halves came from two
\* people and didn't fit.
Asked == /\ Saw("ask") /\ Len(part[Now.page]) = Now.from
         /\ \/ Ask(Now.page, Now.who) /\ UNCHANGED <<owed, sent>>
            \/ Now.page \in sent /\ job[Now.page] = Now.who /\ sent' = sent \ {Now.page} /\ UNCHANGED <<vars, owed>>
            \/ Now.page \in owed /\ job[Now.page] = Now.who /\ owed' = owed \ {Now.page} /\ UNCHANGED <<vars, sent>>
Sent == Saw("sent") /\ job[Now.page] = Now.who /\ Now.page \notin owed /\ Send(Now.page) /\ UNCHANGED <<owed, sent>>
Hung == /\ Saw("hung") /\ job[Now.page] = Now.who /\ UNCHANGED sent
        /\ \/ Drop(Now.page) /\ UNCHANGED owed
           \/ owed' = owed \cup {Now.page} /\ UNCHANGED vars
Killed == Saw("killed") /\ Crash /\ owed' = {} /\ sent' = {}
Rotted == Saw("rotted") /\ Rot(Now.page) /\ UNCHANGED <<owed, sent>>
Finished == Saw("finished") /\ whole = "right" /\ UNCHANGED <<vars, owed, sent>>
Inside == /\ UNCHANGED <<story, i, sent>>
          /\ \/ Settle /\ UNCHANGED owed
             \/ \E p \in Pages \ owed : Good(p) /\ UNCHANGED owed
             \/ \E p \in Pages \ owed : Bad(p) /\ owed' = IF job'[p] = None THEN owed ELSE owed \cup {p}
Start == Init /\ story \in 1..Len(Stories) /\ i = 1 /\ owed = {} /\ sent = {}
Tell == Start /\ [][Asked \/ Sent \/ Hung \/ Killed \/ Rotted \/ Finished \/ Inside \/ Leaves]_all
Explained == i <= Len(Steps) \/ PrintT(<<"explained", story>>)
=========================================================================
