---------------------------- MODULE Erasure ----------------------------
\* A backup can predate an erasure or a writer taking back a comment.
\* Backup and words name IDs whose text is present. A missing body still has a slot.
EXTENDS Naturals
CONSTANT CheckPin
Posts == 1..3
VARIABLES history, gone, backup, ledger, evidence, phase, words
vars == <<history, gone, backup, ledger, evidence, phase, words>>

\* A revision is the cumulative set of erased IDs. Only erasures advance
\* this model's revision. The trusted head is independent of both files.
Init == /\ history = {{}}
        /\ gone = {}
        /\ backup = {}
        /\ ledger = {}
        /\ evidence = "valid"
        /\ phase = "closed"
        /\ words = {}

Erase(i) == /\ i \notin gone
            /\ gone' = gone \cup {i}
            /\ history' = history \cup {gone'}
            /\ words' = words \ {i}
            /\ UNCHANGED <<backup, ledger, evidence, phase>>

\* The operator can select any two revisions, independently. No unfiltered
\* words are served while the destination checks the files.
Prepare == /\ phase # "checking"
           /\ \E rev \in history : backup' = Posts \ rev
           /\ ledger' \in history
           /\ evidence' \in {"valid", "missing pin", "missing ledger",
                             "bad ledger signature", "bad backup signature"}
           /\ phase' = "checking"
           /\ words' = {}
           /\ UNCHANGED <<gone, history>>

\* In this abstraction matching the separately pinned current fingerprint
\* means ledger = gone. A valid signature alone also admits old revisions.
Accept == /\ evidence = "valid"
          /\ (Posts \ backup) \subseteq ledger
          /\ (~CheckPin \/ ledger = gone)

Finish == /\ phase = "checking"
          /\ phase' = IF Accept THEN "open" ELSE "refused"
          /\ words' = IF Accept THEN backup \ ledger ELSE {}
          /\ UNCHANGED <<gone, history, backup, ledger, evidence>>

Next == Prepare \/ Finish \/ (\E i \in Posts : Erase(i))
Spec == Init /\ [][Next]_vars

NeverReturns == words \cap gone = {}
ClosedIsEmpty == phase # "open" => words = {}
KeepsRest == phase = "open" => words = backup \ gone
\* Check the decision at publication. Later erasures can change the head.
RightDecision == [][phase = "checking" /\ phase' # "checking" =>
                    (phase' = "open" <=> (evidence = "valid" /\ ledger = gone))]_vars
=========================================================================
