------------------------------ MODULE Door ------------------------------
\* Who gets in. Ann shares a shelf and gave Ben an invitation. Eve can answer when Ben calls, call Ann herself, and pass on
\* whatever she hears. engine/src/way.rs makes the proof and engine/src/invite.rs asks for it. Each line has a secret that only
\* its two ends know, so a line is its own name here. TLS and HMAC are taken to work: Eve can't make a proof, only repeat one.
EXTENDS Naturals
CONSTANTS Tied,  \* whether what's shown on a line only fits that line
          Again  \* whether the invitation is looked at again for each question
Lines == 1..4
VARIABLES ends, shown, heard, signed, invited, public, asked, leaked, late
vars == <<ends, shown, heard, signed, invited, public, asked, leaked, late>>
Free == "free"
ToAnn == "Ben to Ann"
ToEve == "Ben to Eve"
FromEve == "Eve to Ann"
Nothing == 99
Fits(l) == IF Tied THEN l ELSE 0
Init == /\ ends = [l \in Lines |-> Free] /\ shown = [l \in Lines |-> Nothing] /\ heard = {} /\ signed = {}
        /\ invited = TRUE /\ public = FALSE /\ asked = {} /\ leaked = {} /\ late = {}
\* Ben can't tell who picked up.
Call(l, how) == /\ ends[l] = Free /\ ends' = [ends EXCEPT ![l] = how]
                /\ UNCHANGED <<shown, heard, signed, invited, public, asked, leaked, late>>
\* Ben goes first, whoever it is. Ann only keeps a proof she could check while he was invited.
Prove(l) == /\ ends[l] \in {ToAnn, ToEve} /\ shown[l] = Nothing
            /\ shown' = [shown EXCEPT ![l] = IF ends[l] = ToAnn /\ ~invited THEN Nothing ELSE Fits(l)]
            /\ heard' = IF ends[l] = ToEve THEN heard \cup {Fits(l)} ELSE heard
            /\ UNCHANGED <<ends, signed, invited, public, asked, leaked, late>>
\* Eve plays back anything she ever heard.
Replay(l, p) == /\ ends[l] = FromEve /\ p \in heard /\ invited /\ shown' = [shown EXCEPT ![l] = p]
                /\ UNCHANGED <<ends, heard, signed, invited, public, asked, leaked, late>>
In(l) == public \/ (shown[l] = Fits(l) /\ (Again => invited))
\* Ann answers. The first answer is always her signature over this line, and Eve hears the ones on hers.
Answer(l) == /\ ends[l] \in {ToAnn, FromEve} /\ In(l)
             /\ signed' = signed \cup {<<ends[l], Fits(l)>>}
             /\ leaked' = IF ends[l] = FromEve /\ ~public THEN leaked \cup {l} ELSE leaked
             /\ late' = IF ~public /\ ~invited THEN late \cup {l} ELSE late
             /\ UNCHANGED <<ends, shown, heard, invited, public, asked>>
\* Ben says what he wants, once he has seen her signature for this line. Eve can only show him one that she was given.
Ask(l) == /\ \/ ends[l] = ToAnn /\ <<ToAnn, Fits(l)>> \in signed
             \/ ends[l] = ToEve /\ <<FromEve, Fits(l)>> \in signed
          /\ asked' = asked \cup {l} /\ UNCHANGED <<ends, shown, heard, signed, invited, public, leaked, late>>
End == /\ invited /\ invited' = FALSE /\ UNCHANGED <<ends, shown, heard, signed, public, asked, leaked, late>>
Switch == /\ public' = ~public /\ UNCHANGED <<ends, shown, heard, signed, invited, asked, leaked, late>>
Next == \/ End \/ Switch
        \/ \E l \in Lines : \/ \E how \in {ToAnn, ToEve, FromEve} : Call(l, how)
                            \/ Prove(l) \/ Answer(l) \/ Ask(l) \/ \E p \in heard : Replay(l, p)
Spec == Init /\ [][Next]_vars
\* Nobody who wasn't invited is answered while the shelf is private, whatever they overheard.
NoStranger == leaked = {}
\* Once an invitation has ended, nothing more is answered because of it, even on a line that was already open.
Ended == late = {}
\* Ben never says what he wants to somebody who isn't Ann, even when her shelf is public.
NotFooled == \A l \in asked : ends[l] = ToAnn
=========================================================================
