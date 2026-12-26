---------------------------- MODULE Records ----------------------------
\* Shelf::unread, does, tick and keep in engine/src/shelf/yours{,/forget}.rs.
\* A restored reading date goes with a place. A mark on either page has its
\* own key. Each device starts with a finished, bookmarked chapter and can
\* also receive a stale copy of that initial table at any time.
EXTENDS Naturals, FiniteSets
CONSTANT KeepEmpty
Devices == 1..3
Place == <<"chapter", "place", 0>>
Done == <<"chapter", "done", 0>>
When == <<"chapter", "when", 0>>
Mark(n) == <<"chapter", "mark", n>>
Progress == {Place, Done, When}
Untouched == {Mark(2), <<"other", "place", 0>>, <<"chapter", "retitle", 0>>}
Keys == Progress \cup {Mark(1)} \cup Untouched

Row(v, t) == [value |-> v, at |-> t]
Before == [k \in Keys |-> CASE k = Place -> Row("4", 3)
                            [] k = When -> Row("2", 3)
                            [] k = <<"chapter", "retitle", 0>> -> Row("Dusk", 1)
                            [] OTHER -> Row("1", 3)]
\* One edit of each kind. No different values can tie for the same key
\* here. Sync.lean checks ties for arbitrary timestamps and strings.
Later(a, b) == IF a.at < b.at THEN b ELSE a
Join(a, b) == [k \in Keys |-> Later(a[k], b[k])]
Tick(t) == 1 + (CHOOSE n \in {t[k].at : k \in Keys} : \A k \in Keys : t[k].at <= n)
VARIABLES table, seen
vars == <<table, seen>>
Init == /\ table = [d \in Devices |-> Before]
        /\ seen = [d \in Devices |-> {}]
\* "seen" is a witness for the checks only. It never decides a merge.
Edit(d, action, keys, value) ==
  LET changed == IF ~KeepEmpty /\ action = "reset" THEN Row("", 0)
                 ELSE Row(value, Tick(table[d]))
  IN /\ \A e \in Devices : action \notin seen[e]
     /\ table' = [table EXCEPT ![d] = [k \in Keys |-> IF k \in keys THEN changed ELSE table[d][k]]]
     /\ seen' = [seen EXCEPT ![d] = @ \cup {action}]
Take(d, e) == /\ table' = [table EXCEPT ![e] = Join(@, table[d])]
              /\ seen' = [seen EXCEPT ![e] = @ \cup seen[d]]
Replay(d) == /\ table' = [table EXCEPT ![d] = Join(@, Before)] /\ UNCHANGED seen
Next == \E d \in Devices :
           Edit(d, "reset", Progress, "") \/ Edit(d, "unmark", {Mark(1)}, "")
           \/ ("reset" \in seen[d] /\ Edit(d, "read", {Place}, "2"))
           \/ Replay(d) \/ (\E e \in Devices : Take(d, e))
Spec == Init /\ [][Next]_vars /\ \A d, e \in Devices : WF_vars(Take(d, e))

\* Choosing to read again can set a new page. It cannot restore the
\* previous completion or the old imported date.
ResetHolds == \A d \in Devices : "reset" \in seen[d] =>
  /\ table[d][Place].value = IF "read" \in seen[d] THEN "2" ELSE ""
  /\ table[d][When].value = "" /\ table[d][Done].value = ""
MarkIndependent == \A d \in Devices :
  table[d][Mark(1)].value = IF "unmark" \in seen[d] THEN "" ELSE "1"
OtherKeysStay == \A d \in Devices, k \in Untouched : table[d][k] = Before[k]
Agree == <>[](\A d, e \in Devices : table[d] = table[e])
=========================================================================
