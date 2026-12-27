------------------------------ MODULE Sync ------------------------------
\* Devices read offline and swap everything they know, in any order, including old copies. Each fact is a value and when it
\* was written. The latest wins, and taking something back is a change like any other. engine/src/shelf/yours.rs does this.
EXTENDS Naturals, FiniteSets
CONSTANT Careful \* whether a new change is always later than what it changes, even on a slow clock
Devices == 1..3
Facts == {1} \* one independent record. SyncClock checks the effect of an unrelated timestamp
Edits == 3
Gone == 0 \* taken back, or never there
VARIABLES has, old, all, clock
vars == <<has, old, all, clock>>
Beats(a, b) == a.at > b.at \/ (a.at = b.at /\ a.value > b.value)
Later(a, b) == IF Beats(b, a) THEN b ELSE a
Merge(a, b) == [f \in Facts |-> Later(a[f], b[f])]
Max(a, b) == IF a > b THEN a ELSE b
Newest(d) == has[d][1].at
None == [value |-> Gone, at |-> 0]
Init == /\ has = [d \in Devices |-> [f \in Facts |-> None]] /\ old = has /\ all = {} /\ clock \in [Devices -> 0..1]
\* Everybody's clock says something different, and some of them are slow. `was` is what they could see when they changed it.
Change(d, f, v) ==
  LET at == IF Careful THEN Max(clock[d], Newest(d) + 1) ELSE clock[d]
      new == [value |-> v, at |-> at]
  IN /\ Edits > Cardinality(all) /\ v # has[d][f].value
     /\ has' = [has EXCEPT ![d][f] = Later(new, @)]
     /\ all' = all \cup {[fact |-> f, new |-> new, was |-> has[d][f], n |-> Cardinality(all)]} /\ UNCHANGED <<old, clock>>
Keep(d) == /\ old' = [old EXCEPT ![d] = has[d]] /\ UNCHANGED <<has, all, clock>>
Take(e, box) == /\ has' = [has EXCEPT ![e] = Merge(@, box)] /\ UNCHANGED <<old, all, clock>>
Next == \E d, e \in Devices : Keep(d) \/ Take(e, has[d]) \/ Take(e, old[d]) \/ \E f \in Facts, v \in 0..2 : Change(d, f, v)
Spec == Init /\ [][Next]_vars /\ \A d, e \in Devices : WF_vars(Take(e, has[d]))
\* What you just did always beats what you could see. So whatever you took back stays that way, wherever it's heard.
StaysChanged == \A e \in all : Beats(e.new, e.was)
\* And nobody has anything that nobody did.
Real == \A d \in Devices, f \in Facts : has[d][f] = None \/ \E e \in all : e.fact = f /\ e.new = has[d][f]
NeverBack == [][\A d \in Devices, f \in Facts : ~Beats(has[d][f], has'[d][f])]_vars
Agree == <>[](\A d, e \in Devices : has[d] = has[e])
=========================================================================
