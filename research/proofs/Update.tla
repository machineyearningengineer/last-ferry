----------------------------- MODULE Update -----------------------------
\* Two CLI updaters started from version 0. Each has already checked a
\* different archive. Model only activation, not release selection or trust.
CONSTANTS Lock, Recheck, Preflight, Atomic
Writers == {1, 2}
Absent == 3
Partial == 4
VARIABLES phase, installed, saved, started, previous
vars == <<phase, installed, saved, started, previous>>
Holding == {w \in Writers : phase[w] \in {"copy", "start", "save", "publish", "interrupted"}}
Init == /\ phase = [w \in Writers |-> "ready"]
        /\ installed = 0 /\ saved = Absent /\ started = {0}
        /\ previous = Absent

Move(w, to) == phase' = [phase EXCEPT ![w] = to]
Reserve(w) == /\ phase[w] = "ready" /\ (~Lock \/ Holding = {})
              /\ Move(w, "copy")
              /\ UNCHANGED <<installed, saved, started, previous>>
Copy(w) == /\ phase[w] = "copy" /\ (~Recheck \/ installed = 0)
           /\ Move(w, "start")
           /\ installed' = IF Atomic THEN installed ELSE Partial
           /\ UNCHANGED <<saved, started, previous>>
Start(w) == /\ phase[w] = "start" /\ Move(w, "save")
            /\ started' \in (IF Preflight THEN {started \cup {w}} ELSE {started, started \cup {w}})
            /\ UNCHANGED <<installed, saved, previous>>
Save(w) == /\ phase[w] = "save" /\ Move(w, "publish")
           /\ saved' = installed /\ UNCHANGED <<installed, started, previous>>
Publish(w) == /\ phase[w] = "publish" /\ Move(w, "done")
              /\ installed' = w /\ previous' = installed /\ UNCHANGED <<saved, started>>
\* A copy error, failed start or signal can abandon the stage. A hard stop
\* leaves its lock until someone confirms the writer has stopped and clears it.
Stop(w) == /\ w \in Holding /\ Move(w, "done")
           /\ UNCHANGED <<installed, saved, started, previous>>
Crash(w) == /\ w \in Holding /\ Move(w, "interrupted")
            /\ UNCHANGED <<installed, saved, started, previous>>
Next == \E w \in Writers : Reserve(w) \/ Copy(w) \/ Start(w) \/ Save(w) \/ Publish(w) \/ Stop(w) \/ Crash(w)
Spec == Init /\ [][Next]_vars
OneWriter == \A a,b \in Holding : a = b
Complete == installed \in {0,1,2}
CanStart == installed \in started
NoStaleWrite == previous \in {Absent, 0}
Recoverable == previous = Absent \/ saved = previous
=============================================================================
