-------------------------- MODULE Continuation --------------------------
EXTENDS Naturals
CONSTANT Fault

\* Two window keys, two committed changes per key, two application versions.
\* The queued writer may lose a race to a discard. Power may fail at any step.
\* A SQLite transaction and the switch of active application are each atomic.
\* Rows abstract bytes. "confirm" stands for a view awaiting an explicit action.
\* Version 3 stands for any unreadable payload, including unknown required fields.
\* We check safety, not eventual completion, storage hardware or a specific codec.
\* Replay a negative control by replacing "none" in the configuration with
\* "stale" (Prepare, Discard, Commit), "overwrite" (future write), "forget"
\* (discard prior generation), "cross" (wrong window), "lose" (crash after
\* acknowledgement) or "replay" (restore executes the pending confirmation).
Windows == 1..2
Row(n, v, text) == [rev |-> n, version |-> v, body |-> text]
Empty == Row(0, 1, "none")
Idle == [key |-> 0, expected |-> 0, next |-> Empty]

VARIABLES current, previous, active, ack, pending, phase, shown, effects
Disk == <<current, previous, active>>
Runtime == <<pending, phase, shown>>
vars == <<Disk, ack, Runtime, effects>>

Init ==
  /\ current \in {[w \in Windows |-> Row(0, 1, "confirm")],
                  [w \in Windows |-> IF w = 1 THEN Row(0, 3, "opaque") ELSE Row(0, 1, "draft")]}
  /\ previous = [w \in Windows |-> Empty]
  /\ active = 1
  /\ ack = [w \in Windows |-> 0]
  /\ pending = Idle /\ phase = "idle" /\ shown = "none" /\ effects = 0

\* A compatible previous generation can be inspected for recovery. It never
\* becomes the writable head simply because the application rolled back.
View(r) == IF r.version > active THEN "unsupported"
           ELSE IF r.body = "closed" THEN "none" ELSE r.body

Prepare(w, kind) ==
  LET r == current[w] IN
  /\ phase = "idle" /\ r.rev < 2
  /\ r.version <= active \/ Fault = "overwrite"
  /\ CASE kind = "migrate" -> r.version = 1 /\ active = 2 /\ r.body # "closed"
       [] kind = "save" -> TRUE
  /\ pending' = [key |-> w, expected |-> r.rev,
                 next |-> Row(r.rev + 1, active,
                              IF kind = "migrate" THEN r.body
                              ELSE IF r.body = "closed" THEN "new" ELSE "draft")]
  /\ phase' = kind
  /\ UNCHANGED <<Disk, ack, shown, effects>>

Commit ==
  /\ phase \in {"save", "migrate"}
  /\ current[pending.key].rev = pending.expected \/ Fault = "stale"
  /\ current' = [current EXCEPT ![IF Fault = "cross" THEN 3 - pending.key ELSE pending.key] = pending.next]
  /\ previous' = IF Fault = "forget" THEN previous
                 ELSE [previous EXCEPT ![pending.key] = current[pending.key]]
  /\ phase' = "written" /\ shown' = "none"
  /\ UNCHANGED <<active, ack, pending, effects>>

\* A second writer discards what is in front of it, including the draft.
\* The revision survives closure. Reopening can create only a fresh draft.
Discard(w) ==
  LET r == current[w] IN
  /\ r.rev < 2 /\ r.version <= active /\ r.body # "closed"
  /\ current' = [current EXCEPT ![w] = Row(r.rev + 1, active, "closed")]
  /\ previous' = [previous EXCEPT ![w] = Empty]
  /\ ack' = [ack EXCEPT ![w] = r.rev + 1]
  /\ shown' = "none"
  /\ UNCHANGED <<active, pending, phase, effects>>

Finish ==
  /\ phase = "written"
  /\ ack' = [ack EXCEPT ![pending.key] =
                  IF @ > pending.next.rev THEN @ ELSE pending.next.rev]
  /\ phase' = "idle" /\ pending' = Idle
  /\ UNCHANGED <<Disk, shown, effects>>

StageSwitch ==
  /\ phase = "idle"
  /\ phase' = IF active = 1 THEN "activate" ELSE "rollback"
  /\ UNCHANGED <<Disk, ack, pending, shown, effects>>

Switch ==
  /\ phase \in {"activate", "rollback"}
  /\ active' = IF phase = "activate" THEN 2 ELSE 1
  /\ phase' = "idle" /\ shown' = "none"
  /\ UNCHANGED <<current, previous, pending, ack, effects>>

Restore(w) ==
  /\ shown' = View(current[w])
  /\ effects' = IF Fault = "replay" /\ shown' = "confirm" THEN 1 ELSE effects
  /\ UNCHANGED <<Disk, ack, pending, phase>>

Crash ==
  /\ phase' = "idle" /\ pending' = Idle /\ shown' = "none"
  /\ current' = [w \in Windows |-> IF Fault = "lose" /\ ack[w] > 0 THEN previous[w] ELSE current[w]]
  /\ UNCHANGED <<previous, active, ack, effects>>

Next == Commit \/ Finish \/ StageSwitch \/ Switch \/ Crash
        \/ (\E w \in Windows : Prepare(w, "save") \/ Prepare(w, "migrate") \/ Discard(w) \/ Restore(w))
Spec == Init /\ [][Next]_vars

NoReplay == effects = 0
Acknowledged == \A w \in Windows : ack[w] <= current[w].rev
Closed == \A w \in Windows : current[w].body = "closed" => previous[w] = Empty
ReadOnly == [][\A w \in Windows : current[w].version > active =>
                UNCHANGED <<current[w], previous[w]>>]_vars
Fresh == [][\A w \in Windows : current'[w] # current[w] =>
           /\ current'[w].rev = current[w].rev + 1
           /\ (current[w].body = "closed" => current'[w].body = "new")]_vars
Targeted == [][phase' = "written" /\ phase # "written" =>
              \A w \in Windows \ {pending.key} : UNCHANGED <<current[w], previous[w]>>]_vars
Isolated == [][\A w \in Windows : current'[w] # current[w] =>
              \A other \in Windows \ {w} : UNCHANGED <<current[other], previous[other]>>]_vars
Retained == [][\A w \in Windows : current'[w] # current[w] /\ current'[w].body # "closed" =>
              previous'[w] = current[w]]_vars
Migrates == [][phase = "migrate" /\ phase' = "written" =>
              current'[pending.key].body = current[pending.key].body]_vars
=========================================================================
