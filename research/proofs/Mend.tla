------------------------------ MODULE Mend ------------------------------
\* A damaged CBZ in engine/src/repair.rs. Unlike Repair.tla, this is about a reader's file.
\* Only the original file and the answer matter. Work in a temporary file dies with the process.
EXTENDS Naturals, FiniteSets
Pages == 1..3
VARIABLES damaged, missing, disk, result
vars == <<damaged, missing, disk, result>>
Init == /\ damaged \in SUBSET Pages \ {{}}
        /\ missing = damaged /\ disk = "damaged" /\ result = "working"
Working == result = "working" /\ missing # {}
Edit == Working /\ disk = "damaged" /\ disk' = "edited" /\ UNCHANGED <<damaged, missing, result>>
Receive(p) == Working /\ p \in missing /\ missing' = missing \ {p} /\ UNCHANGED <<damaged, disk, result>>
Stop(why) == Working /\ result' = why /\ UNCHANGED <<damaged, missing, disk>>
Settle == /\ result = "working" /\ missing = {}
          /\ result' = IF disk = "edited" THEN "left" ELSE "mended"
          /\ disk' = IF disk = "edited" THEN disk ELSE "whole"
          /\ UNCHANGED <<damaged, missing>>
Next == Edit \/ (\E p \in Pages : Receive(p)) \/ Stop("left") \/ Stop("killed") \/ Settle
Spec == Init /\ [][Next]_vars
Whole == (disk = "whole") <=> (result = "mended" /\ missing = {})
Kept == result \in {"left", "killed"} => disk \in {"damaged", "edited"}
NoOverwrite == [][disk = "edited" => disk' = "edited"]_vars
=========================================================================
