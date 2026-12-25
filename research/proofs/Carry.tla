------------------------------ MODULE Carry ------------------------------
\* A chapter was fixed, so there are two versions of it, and what you did in the old one is done in the new one too. Each
\* device gets the new one whenever it does. engine/src/shelf/fixes.rs does this. Sync.tla has the rest of how devices agree.
EXTENDS Naturals, FiniteSets
CONSTANT Careful \* whether something that's brought along keeps the time you did it
Devices == 1..3
Versions == 1..2 \* the old one and the fixed one
Edits == 3
Gone == 0 \* taken back, or never there
VARIABLES has, new, all
vars == <<has, new, all>>
\* `has` is one mark in each version, `new` is who has the fixed one, and `all` is everything you ever did. `n` says which of
\* those a mark comes from. No device knows it. It's only here to check the rest.
None == [value |-> Gone, at |-> 0, n |-> 0]
Beats(a, b) == a.at > b.at \/ (a.at = b.at /\ a.value > b.value)
Later(a, b) == IF Beats(b, a) THEN b ELSE a
Newest(d) == IF has[d][1].at > has[d][2].at THEN has[d][1].at ELSE has[d][2].at
Plain(f) == <<f.value, f.at>>
Init == has = [d \in Devices |-> [v \in Versions |-> None]] /\ new = {} /\ all = {}
Get(d) == d \notin new /\ new' = new \cup {d} /\ UNCHANGED <<has, all>>
\* You mark it or take that back, in either version that's here.
Change(d, v, value) ==
  LET f == [value |-> value, at |-> Newest(d) + 1, n |-> Cardinality(all) + 1]
      knew == {has[d][w].n : w \in Versions}
  IN /\ Cardinality(all) < Edits /\ (v = 2 => d \in new) /\ value # has[d][v].value
     /\ has' = [has EXCEPT ![d][v] = f] /\ all' = all \cup {[v |-> v, f |-> f, knew |-> knew]} /\ UNCHANGED new
\* A device that hears of a version it hasn't got keeps what it hears, and passes it on.
Hear(d, e) == has' = [has EXCEPT ![d] = [v \in Versions |-> Later(@[v], has[e][v])]] /\ UNCHANGED <<new, all>>
Bring(d) ==
  LET old == has[d][1]
      it == IF Careful \/ old = None THEN old ELSE [old EXCEPT !.at = Newest(d) + 1]
  IN /\ d \in new /\ (~Careful => old.value # has[d][2].value /\ Newest(d) < 5)
     /\ has' = [has EXCEPT ![d][2] = Later(@, it)] /\ UNCHANGED <<new, all>>
Next == \E d, e \in Devices : Get(d) \/ Bring(d) \/ Hear(d, e) \/ \E v \in Versions, value \in 0..1 : Change(d, v, value)
Spec == Init /\ [][Next]_vars /\ \A d, e \in Devices : WF_vars(Get(d)) /\ WF_vars(Bring(d)) /\ WF_vars(Hear(d, e))
\* Whoever has heard what you did never goes back to something you could see when you did it.
StaysChanged == \A e \in all, d \in Devices : ~Beats(e.f, has[d][e.v]) => has[d][e.v].n \notin e.knew
\* In the end every device has the last thing you did, whichever version you did it in.
Arrives == <>[](\A d \in Devices : \A e \in all : ~Beats(e.f, has[d][2]))
Agree == <>[](\A d, e \in Devices, v \in Versions : Plain(has[d][v]) = Plain(has[e][v]))
=========================================================================
