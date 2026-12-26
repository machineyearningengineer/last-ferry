------------------------------ MODULE Import ------------------------------
\* One operation, two reviewed fields. Each has one durable identity. "written"
\* is a durable marker committed with the value, before the UI receives it.
EXTENDS Naturals
CONSTANT Fault
Items == 1..2
VARIABLES phase, revision, approved, connected, journal, value, edited, writes,
          permitted, remote, sends
vars == <<phase,revision,approved,connected,journal,value,edited,writes,permitted,remote,sends>>
Local == <<journal,value,edited,writes>>
Wire == <<permitted,remote,sends>>
Init == /\ phase = "review" /\ revision = 0 /\ approved = 2 /\ connected = TRUE
        /\ journal = [i \in Items |-> "pending"] /\ value = [i \in Items |-> "old"]
        /\ edited = {} /\ writes = [i \in Items |-> 0]
        /\ permitted = FALSE /\ remote = "idle" /\ sends = 0

Approve == /\ phase = "review" /\ connected
           /\ phase' = "apply" /\ approved' = revision
           /\ UNCHANGED <<revision,connected,Local,Wire>>
Change == /\ phase = "apply" /\ revision = 0 /\ revision' = 1
          /\ permitted' = FALSE /\ UNCHANGED <<phase,approved,connected,Local,remote,sends>>
Review == /\ phase = "apply" /\ approved # revision /\ phase' = "review"
          /\ UNCHANGED <<revision,approved,connected,Local,Wire>>
Edit(i) == /\ i \notin edited /\ edited' = edited \cup {i}
           /\ \E choice \in {"mine","new"} : value' = [value EXCEPT ![i] = choice]
           /\ UNCHANGED <<phase,revision,approved,connected,journal,writes,Wire>>
Apply(i) == /\ phase = "apply" /\ connected /\ journal[i] = "pending"
            /\ revision = approved \/ Fault = "stale"
            /\ i \notin edited /\ writes[i] < 2
            /\ value' = [value EXCEPT ![i] = "new"]
            /\ writes' = [writes EXCEPT ![i] = @ + 1]
            /\ journal' = [journal EXCEPT ![i] = "written"]
            /\ UNCHANGED <<phase,revision,approved,connected,edited,Wire>>
Confirm(i) == /\ phase = "apply" /\ journal[i] = "written"
              /\ journal' = [journal EXCEPT ![i] = "complete"]
              /\ UNCHANGED <<phase,revision,approved,connected,value,writes,edited,Wire>>
Pause == /\ phase \in {"apply","undo"}
         /\ phase' = IF phase = "apply" THEN "paused" ELSE "undoPaused"
         /\ UNCHANGED <<revision,approved,connected,Local,Wire>>
Resume == /\ phase \in {"paused","undoPaused"} /\ (connected \/ phase = "undoPaused")
          /\ phase' = IF phase = "paused" THEN "apply" ELSE "undo"
          /\ journal' = [i \in Items |-> IF journal[i] = "written"
                        THEN IF Fault = "forget" THEN "pending" ELSE "complete"
                        ELSE journal[i]]
          /\ UNCHANGED <<revision,approved,connected,value,edited,writes,Wire>>
Cancel == /\ phase \in {"apply","paused","review"} /\ phase' = "stopped"
          /\ UNCHANGED <<revision,approved,connected,Local,Wire>>
StartUndo == /\ phase \in {"stopped","apply","paused","review"}
             /\ phase' = "undo" /\ UNCHANGED <<revision,approved,connected,Local,Wire>>
Undo(i) == /\ phase = "undo" /\ journal[i] \in {"written","complete"}
           /\ journal' = [journal EXCEPT ![i] = "settled"]
           /\ value' = IF i \in edited /\ Fault # "force" THEN value
                       ELSE [value EXCEPT ![i] = "old"]
           /\ UNCHANGED <<phase,revision,approved,connected,edited,writes,Wire>>
Disconnect == /\ connected /\ connected' = FALSE
              /\ UNCHANGED <<phase,revision,approved,Local,Wire>>
Permit == /\ phase = "apply" /\ connected /\ ~permitted /\ permitted' = TRUE
          /\ UNCHANGED <<phase,revision,approved,connected,Local,remote,sends>>
Send == /\ phase = "apply" /\ connected /\ approved = revision
        /\ permitted \/ Fault = "silent"
        /\ remote = "idle" \/ (Fault = "retry" /\ remote = "uncertain")
        /\ remote' \in {"uncertain","acknowledged"} /\ sends < 2 /\ sends' = sends + 1
        /\ UNCHANGED <<phase,revision,approved,connected,Local,permitted>>
Next == Approve \/ Change \/ Review \/ Pause \/ Resume \/ Cancel \/ StartUndo \/ Disconnect
        \/ Permit \/ Send \/ (\E i \in Items : Apply(i) \/ Edit(i) \/ Confirm(i) \/ Undo(i))
Spec == Init /\ [][Next]_vars
Once == \A i \in Items : writes[i] <= 1
Preserved == [][\A i \in edited : value'[i] = value[i]]_vars
Explicit == [][sends' # sends => (permitted /\ connected /\ phase = "apply" /\ approved = revision)]_vars
NoReplay == sends <= 1
Fresh == [][writes' # writes => (connected /\ phase = "apply" /\ revision = approved)]_vars
SafeExit == [][connected # connected' => UNCHANGED <<Local,sends>>]_vars
Preview == [][phase = "review" => UNCHANGED <<writes,sends>>]_vars
===============================================================================
