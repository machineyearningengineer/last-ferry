------------------------------- MODULE Pile -------------------------------
\* A pile is comics in your own order, and two devices can both move them while apart. engine/src/shelf/piles.rs does this.
\* Each comic has a place that can always have another before and after it, so moving one says nothing about the rest.
EXTENDS Naturals, Sequences, FiniteSets
CONSTANTS Apart, \* whether being in the pile and where it is there are two facts
          Own,   \* whether a place ends with the comic's own number
          Ticks  \* how many things can be said
Devices == 1..2
Comics == 1..3
Digits == 0..3
Places == UNION {[1..n -> Digits] : n \in 1..2}
VARIABLES in, place, added
vars == <<in, place, added>>
\* What each device was told: which comics are in, and their places. `added` is only here to check the rest: every time
\* somebody put in one that wasn't there.
RECURSIVE Before(_, _)
Before(a, b) == IF b = <<>> THEN FALSE ELSE IF a = <<>> THEN TRUE
                ELSE a[1] < b[1] \/ (a[1] = b[1] /\ Before(Tail(a), Tail(b)))
Starts(a, b) == Len(a) <= Len(b) /\ SubSeq(b, 1, Len(a)) = a
Start(c) == [to |-> <<c, c>>, at |-> 0]
Init == /\ in = [d \in Devices |-> [c \in Comics |-> [yes |-> c < 3, at |-> 0]]]
        /\ place = [d \in Devices |-> [c \in Comics |-> Start(c)]] /\ added = {<<1, 0>>, <<2, 0>>}
Has(d) == {c \in Comics : in[d][c].yes}
\* Which of two comes first, on this device.
First(d, a, b) == LET x == place[d][a].to y == place[d][b].to IN Before(x, y) \/ (x = y /\ a < b)
Max(s) == CHOOSE n \in s : \A m \in s : m <= n
Tick(d) == 1 + Max({in[d][c].at : c \in Comics} \cup {place[d][c].at : c \in Comics})
\* The shortest place after one and before another, whatever is written after it. An empty one is an open end.
Fits(m, low, high) == Before(low, m) /\ (high = <<>> \/ (Before(m, high) /\ ~Starts(m, high)))
Between(low, high) == LET all == {m \in Places : Fits(m, low, high)} IN CHOOSE m \in all : \A o \in all : Len(m) <= Len(o)
Beside(d, c, low, high) == \* nothing else is between these two. 0 is an end
  LET rest == Has(d) \ {c} IN
  /\ low \in rest \cup {0} /\ high \in rest \cup {0} /\ (low # 0 /\ high # 0 => First(d, low, high))
  /\ \A o \in rest \ {low, high} : (low # 0 /\ First(d, o, low)) \/ (high # 0 /\ First(d, high, o))
  /\ (low = 0 /\ high = 0 => rest = {})
To(d, n) == IF n = 0 THEN <<>> ELSE place[d][n].to
Put(d, c, low, high) ==
  LET mid == Between(To(d, low), To(d, high)) new == IF Own THEN mid \o <<c>> ELSE mid IN
  /\ Tick(d) <= Ticks /\ Beside(d, c, low, high) /\ \E m \in Places : Fits(m, To(d, low), To(d, high))
  /\ place' = [place EXCEPT ![d][c] = [to |-> new, at |-> Tick(d)]]
  /\ in' = IF Apart /\ in[d][c].yes THEN in ELSE [in EXCEPT ![d][c] = [yes |-> TRUE, at |-> Tick(d)]]
  /\ added' = IF in[d][c].yes THEN added ELSE added \cup {<<c, Tick(d)>>}
Off(d, c) == /\ in[d][c].yes /\ Tick(d) <= Ticks
             /\ in' = [in EXCEPT ![d][c] = [yes |-> FALSE, at |-> Tick(d)]] /\ UNCHANGED <<place, added>>
Later(a, b) == IF a.at > b.at \/ (a.at = b.at /\ a.yes) THEN a ELSE b
Further(a, b) == IF a.at > b.at \/ (a.at = b.at /\ Before(b.to, a.to)) THEN a ELSE b
Hear(d, e) == /\ in' = [in EXCEPT ![d] = [c \in Comics |-> Later(@[c], in[e][c])]]
              /\ place' = [place EXCEPT ![d] = [c \in Comics |-> Further(@[c], place[e][c])]] /\ UNCHANGED added
Next == \E d, e \in Devices : Hear(d, e) \/ \E c \in Comics : Off(d, c) \/ \E low, high \in {0} \cup Comics : Put(d, c, low, high)
Spec == Init /\ [][Next]_vars /\ \A d, e \in Devices : WF_vars(Hear(d, e))
\* What's in was put in. So one you took off never comes back because another device only moved it.
PutIn == \A d \in Devices, c \in Comics : in[d][c].yes => <<c, in[d][c].at>> \in added
\* No two have the same place, or nothing could ever go between them.
Room == \A d \in Devices : \A a, b \in Has(d) : a # b => place[d][a].to # place[d][b].to
\* It's where you put it at once, and the rest are in the order they were.
AtOnce == [][\A d \in Devices, c \in Comics, low, high \in {0} \cup Comics : Put(d, c, low, high) =>
  /\ c \in Has(d)' /\ (low # 0 => First(d, low, c)') /\ (high # 0 => First(d, c, high)')
  /\ \A a, b \in Has(d) \ {c} : First(d, a, b)' = First(d, a, b)]_vars
Agree == <>[](in[1] = in[2] /\ place[1] = place[2])
===========================================================================
