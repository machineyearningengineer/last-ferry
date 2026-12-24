------------------------------ MODULE Gone ------------------------------
\* Removing a chapter from all your devices, and changing your mind. engine/src/gone.rs does this. Each device that hears of
\* it puts its file in a hidden folder, and deletes it after a few days of being on. One of them may be off for years.
EXTENDS Naturals, FiniteSets
CONSTANT Careful \* whether a device remembers what was removed, even after it deleted the file
Devices == 1..3
Days == 2   \* thirty, really
Edits == 3
VARIABLES file, days, fact, last, knew
vars == <<file, days, fact, last, knew>>
\* `file` is where a device has the chapter: on its shelf, in the hidden folder or nowhere. `last` is what you really want
\* and `knew` is the latest removal each device ever heard of. Those two are only here to check the rest.
None == [gone |-> FALSE, at |-> 0]
Beats(a, b) == a.at > b.at \/ (a.at = b.at /\ a.gone /\ ~b.gone)
Init == /\ file \in [Devices -> {"shelf", "nowhere"}] /\ days = [d \in Devices |-> 0]
        /\ fact = [d \in Devices |-> None] /\ last = None /\ knew = days
\* What a device does as soon as it knows something: the file goes, or comes back.
Settled(f, k) == IF k.gone THEN (IF f = "shelf" THEN "hidden" ELSE f) ELSE (IF f = "hidden" THEN "shelf" ELSE f)
Know(d, k) == /\ fact' = [fact EXCEPT ![d] = k] /\ file' = [file EXCEPT ![d] = Settled(@, k)]
              /\ days' = [days EXCEPT ![d] = 0] /\ knew' = [knew EXCEPT ![d] = IF k.gone THEN k.at ELSE @]
\* You remove it, or bring it back, on any device. That's always later than whatever this device had heard, though another
\* one that's off may have done something else.
Say(d, gone) == LET k == [gone |-> gone, at |-> fact[d].at + 1]
                IN k.at <= Edits /\ fact[d].gone # gone /\ Know(d, k) /\ last' = IF Beats(k, last) THEN k ELSE last
Hear(d, e) == /\ Beats(fact[e], fact[d]) /\ Know(d, fact[e]) /\ UNCHANGED last
\* Another day this device was on.
Day(d) == /\ file[d] = "hidden" /\ days' = [days EXCEPT ![d] = @ + 1]
          /\ file' = [file EXCEPT ![d] = IF days[d] + 1 = Days THEN "nowhere" ELSE @]
          /\ fact' = [fact EXCEPT ![d] = IF ~Careful /\ days[d] + 1 = Days THEN None ELSE @] /\ UNCHANGED <<last, knew>>
\* It's listed on another device's shelf, so it comes when you open it. Unless this one knows it was removed.
Open(d, e) == /\ file[d] = "nowhere" /\ file[e] = "shelf" /\ ~fact[d].gone
              /\ file' = [file EXCEPT ![d] = "shelf"] /\ UNCHANGED <<days, fact, last, knew>>
Next == \E d, e \in Devices : Say(d, TRUE) \/ Say(d, FALSE) \/ Hear(d, e) \/ Day(d) \/ Open(d, e)
Spec == Init /\ [][Next]_vars /\ \A d, e \in Devices : WF_vars(Hear(d, e))
\* A device never has it on its shelf while it knows it was removed, and never hides it otherwise.
Fits == \A d \in Devices : (file[d] = "shelf" => ~fact[d].gone) /\ (file[d] = "hidden" => fact[d].gone)
\* If it's removed and this device heard so, it isn't on its shelf again, whoever comes back after however long.
StaysGone == \A d \in Devices : last.gone /\ knew[d] = last.at => file[d] # "shelf"
\* Nothing goes straight from a shelf to nowhere, and nothing's deleted before its days are over.
KeptAWhile == [][\A d \in Devices : file'[d] = "nowhere" /\ file[d] # "nowhere" => file[d] = "hidden" /\ days[d] + 1 = Days]_vars
Agree == <>[](\A d \in Devices : fact[d] = last)
=========================================================================
