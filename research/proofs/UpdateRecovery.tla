------------------------- MODULE UpdateRecovery -------------------------
EXTENDS Update, Naturals
CONSTANT Fault

\* One forward publication using Update's writer 1, then one offline restore.
\* The saved CLI is 0. The replacement is 1. A completed atomic rename or
\* SQLite commit survives power loss. Unfinished work can be abandoned.
VARIABLES mode, restore, row, ack, pending
data == <<row, ack, pending>>
all == <<vars, mode, restore, data>>

\* Two edits alternate between the original page and a deliberate move back.
\* A revision counts user edits only. Migration changes the representation.
Value(n) == IF n = 1 THEN [page |-> 1, marks |-> {2}]
                     ELSE [page |-> 2, marks |-> {1}]
Row(n, format, value) == [rev |-> n, format |-> format, value |-> value]
Original == Row(0, "legacy", Value(0))
Idle == "idle"
Empty == Row(0, "empty", Value(0))

\* The fixture represents how this candidate handles the current format.
\* A writer may skip one edit or produce bytes only one program can read.
Reads(g, r) == CASE r.format = "legacy" -> TRUE
                 [] r.format = "current" -> g = 1 \/ mode # "cannotRead"
                 [] r.format = "oldOnly" -> g = 0
                 [] r.format = "newOnly" -> g = 1
Write(g, r) ==
  LET n == r.rev + 1
      value == Value(n)
      result == CASE mode = "page" -> [value EXCEPT !.page = r.value.page]
                  [] mode = "remove" -> [value EXCEPT !.marks = @ \cup r.value.marks]
                  [] mode = "add" -> [value EXCEPT !.marks = {}]
                  [] OTHER -> value
  IN IF g = 1 THEN Row(n, "current", value)
     ELSE IF r.format = "legacy" THEN Row(n, "legacy", value)
     ELSE Row(n, IF mode \in {"oldOnly", "newOnly"} THEN mode ELSE "current", result)

\* check_reader works on an isolated fixture. It cannot edit the live row.
Fixture == Row(0, "current", Value(0))
Edited == Write(0, Fixture)
Check(g) == Reads(g, Edited) /\ Edited.value = Value(1)

Begin ==
  /\ Init
  /\ mode \in {"ok", "cannotRead", "page", "remove", "add", "oldOnly", "newOnly"}
  /\ restore = Idle /\ row = Original /\ ack = 0 /\ pending = Empty

Forward ==
  /\ Reserve(1) \/ Copy(1) \/ Start(1) \/ Save(1) \/ Publish(1)
  /\ UNCHANGED <<mode, restore, data>>

Probe ==
  /\ installed = 1 /\ saved = 0
  /\ CASE restore = Idle -> restore' = "reserved"
       [] restore = "reserved" -> restore' = "copied"
       [] restore = "copied" -> restore' = "started"
       [] restore = "started" -> restore' = "read"
       [] restore = "read" -> Reads(0, Fixture) /\ restore' = (IF Fault = "skipEdit" THEN "publish" ELSE "write")
       [] restore = "write" -> restore' = "checkOld"
       [] restore = "checkOld" -> (Check(0) \/ Fault = "skipOld") /\ restore' = "checkNew"
       [] restore = "checkNew" -> (Check(1) \/ Fault = "skipNew") /\ restore' = "publish"
       [] OTHER -> FALSE
  /\ UNCHANGED <<vars, mode, data>>

\* A restore replaces only the executable. It does not republish the backup.
Rollback ==
  /\ restore = "publish" /\ installed' = saved /\ restore' = Idle
  /\ row' = IF Fault = "rewind" THEN Original ELSE row
  /\ UNCHANGED <<phase, saved, previous, started, ack, pending, mode>>

\* A process already running can commit even while the executable switches.
Prepare ==
  /\ pending = Empty /\ Reads(installed, row)
  /\ \/ (row.rev < 2 /\ pending' = Write(installed, row))
     \/ (installed = 1 /\ row.format = "legacy" /\ pending' = [row EXCEPT !.format = "current"])
  /\ UNCHANGED <<vars, mode, restore, row, ack>>
Commit ==
  /\ pending # Empty /\ row' = pending /\ pending' = Empty
  /\ UNCHANGED <<vars, mode, restore, ack>>
Acknowledge ==
  /\ row.rev > ack /\ ack' = row.rev
  /\ UNCHANGED <<vars, mode, restore, row, pending>>

\* Reboot includes clearing an abandoned lock after confirming writer exit.
\* Faults simulate losing a completed DB commit or the new executable.
PowerLoss ==
  /\ restore' = Idle /\ pending' = Empty
  /\ phase' = IF phase[1] = "done" THEN phase ELSE [phase EXCEPT ![1] = "ready"]
  /\ row' = IF Fault = "lose" THEN Original ELSE row
  /\ installed' = IF Fault = "unflushed" THEN 0 ELSE installed
  /\ UNCHANGED <<saved, previous, started, ack, mode>>

Step == Forward \/ Probe \/ Rollback \/ Prepare \/ Commit \/ Acknowledge \/ PowerLoss
Recovery == Begin /\ [][Step]_all
Durable == row.rev >= ack
Intact == row.value = Value(row.rev)
Usable == Reads(installed, row) \/ (saved = 0 /\ Reads(saved, row))
\* After rollback, even the next edit must reopen with either program.
RoundTrip == (phase[1] = "done" /\ installed = 0) =>
             /\ Reads(0, row) /\ Reads(1, row)
             /\ IF row.rev < 2 THEN
                   LET later == Write(0, row)
                   IN Reads(0, later) /\ Reads(1, later) /\ later.value = Value(row.rev + 1)
                ELSE TRUE
=============================================================================
