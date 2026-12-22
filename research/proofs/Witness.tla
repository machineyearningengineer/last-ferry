----------------------------- MODULE Witness -----------------------------
\* A stolen publisher key signs two different versions of one release. Can two readers be shown different ones?
EXTENDS Naturals, FiniteSets
CONSTANT Need
Witnesses == {"w1", "w2", "w3", "w4"}
Crooked == {"w4"}
Versions == {"real", "fake"}
VARIABLES signed, shown
vars == <<signed, shown>>
Init == signed = [w \in Witnesses |-> {}] /\ shown = {}
\* An honest witness signs the first version it sees and never a second. A crooked one signs anything.
Sign(w, v) == /\ (w \in Crooked \/ signed[w] = {}) /\ signed' = [signed EXCEPT ![w] = @ \cup {v}] /\ UNCHANGED shown
Show(v) == /\ Cardinality({w \in Witnesses : v \in signed[w]}) >= Need /\ shown' = shown \cup {v} /\ UNCHANGED signed
Next == \E v \in Versions : Show(v) \/ \E w \in Witnesses : Sign(w, v)
OneTruth == Cardinality(shown) <= 1
==========================================================================
