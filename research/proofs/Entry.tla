------------------------------ MODULE Entry ------------------------------
\* What you remember about a comic, and which series on each device it's about. engine/src/shelf/entries.rs does this.
\* You say that a series is the comic, or that it isn't, on any device, and each finds the same out about its own folders.
EXTENDS Naturals, FiniteSets
CONSTANTS Names, \* whether taking a series off is said about its name, or only ends what this device goes by now
          Shy,   \* whether only a series known by its name tells its new chapters what they're from
          Slots, \* how many series with one name can each be told apart
          Twin,  \* whether the other series has nothing in common with this one but its name
          Ticks  \* how many things can be said
Devices == 1..2
\* "Best of" has two chapters of the series and one from elsewhere. The twin is another comic that's called the same.
Series == {"it", "best"}
Of == IF Twin THEN [it |-> {1, 2}, best |-> {3, 4}] ELSE [it |-> {1, 2, 3}, best |-> {1, 2, 4}]
VARIABLES has, called, said, points, off
vars == <<has, called, said, points, off>>
\* `has` is which chapters are on a device, and `called` what the series' folder is called there. The next two are what a
\* device was told: for each name, whether a series called that is the comic, and which chapters came with that name.
\* `off` is only here to check the rest: when each series was last taken off.
All == (IF Twin THEN {"it", "other"} ELSE {"it", "other", "best"}) \X (1..Slots)
Never == [yes |-> FALSE, at |-> 0]
Later(a, b) == IF a.at > b.at \/ (a.at = b.at /\ a.yes) THEN a ELSE b
Max(s) == CHOOSE n \in s : \A m \in s : m <= n
Min(s) == CHOOSE n \in s : \A m \in s : n <= m
Name(d, s) == IF s = "it" THEN called[d] ELSE IF Twin THEN "it" ELSE "best"
Here(d, s) == Of[s] \cap has[d]
Init == /\ has \in [Devices -> {{1, 4}, {1, 2, 4}, {1, 2, 3, 4}}] /\ called \in [Devices -> {"it", "other"}]
        /\ said = [d \in Devices |-> [n \in All |-> Never]] /\ points = [d \in Devices |-> {}]
        /\ off = [d \in Devices |-> [s \in Series |-> 0]]
        \* The two devices follow the same rules, so starting them the other way round would only check it all again.
        /\ LET start(d) == 2 * Cardinality(has[d]) + (IF called[d] = "it" THEN 1 ELSE 0) IN start(1) <= start(2)
Tick(d) == 1 + Max({said[d][n].at : n \in All})
Pointing(d, n) == {c \in 1..4 : <<c, n>> \in points[d]}
\* The names a series has here that one of its chapters came with.
Known(d, s) == {n \in {Name(d, s)} \X (1..Slots) : Here(d, s) \cap Pointing(d, n) # {}}
\* The last thing said about any of them counts for the whole series.
Counts(d, s, n) == said[d][n].yes /\ \A m \in Known(d, s) : said[d][m].yes \/ said[d][m].at <= said[d][n].at
ByName(d, s, n) == Counts(d, s, n) /\ n \in Known(d, s)
\* If no series here has that name, it's the one that has most of its chapters, or is mostly made of them.
ByMost(d, s, n) == LET both == Cardinality(Here(d, s) \cap Pointing(d, n))
                   IN /\ Counts(d, s, n) /\ \A t \in Series : n \notin Known(d, t)
                      /\ both * 2 > Cardinality(Pointing(d, n)) \/ both * 2 > Cardinality(Here(d, s))
Goes(d, s) == {n \in All : ByName(d, s, n) \/ ByMost(d, s, n)}
\* Its name, and the first slot of it that no other series here goes by, or did.
Own(d, s) == LET free == {k \in 1..Slots : \A t \in Series \ {s} : <<Name(d, s), k>> \notin Known(d, t) \cup Goes(d, t)}
             IN <<Name(d, s), IF free = {} THEN Slots ELSE Min(free)>>
Say(d, s, ns, yes) == /\ said' = [said EXCEPT ![d] = [n \in All |-> IF n \in ns THEN [yes |-> yes, at |-> Tick(d)] ELSE @[n]]]
                      /\ points' = [points EXCEPT ![d] = @ \cup (Here(d, s) \X (ns \cap ({Name(d, s)} \X (1..Slots))))]
                      /\ Tick(d) <= Ticks /\ UNCHANGED <<has, called>>
\* You say this series is the comic, or that it isn't.
Join(d, s) == (\A n \in Goes(d, s) : ~ByName(d, s, n)) /\ Say(d, s, {Own(d, s)}, TRUE) /\ off' = [off EXCEPT ![d][s] = 0]
Part(d, s) == /\ Goes(d, s) # {} \/ \A n \in Known(d, s) : said[d][n].at = 0 \/ said[d][n].yes
              /\ off' = [off EXCEPT ![d][s] = Tick(d)]
              /\ Say(d, s, IF Names THEN {Own(d, s)} ELSE Goes(d, s), FALSE)
\* Another chapter comes, or a device looks through a series again.
Arrive(d) == 3 \notin has[d] /\ has' = [has EXCEPT ![d] = @ \cup {3}] /\ UNCHANGED <<called, said, points, off>>
Look(d, s) == LET new == Here(d, s) \X {n \in Goes(d, s) : Shy => ByName(d, s, n)} IN
  ~(new \subseteq points[d]) /\ points' = [points EXCEPT ![d] = @ \cup new] /\ UNCHANGED <<has, called, said, off>>
\* One device tells the other everything it was told.
Hear(d, e) == /\ said' = [said EXCEPT ![d] = [n \in All |-> Later(@[n], said[e][n])]]
              /\ points' = [points EXCEPT ![d] = @ \cup points[e]] /\ UNCHANGED <<has, called, off>>
Next == \E d, e \in Devices, s \in Series : Join(d, s) \/ Part(d, s) \/ Arrive(d) \/ Look(d, s) \/ Hear(d, e)
Spec == Init /\ [][Next]_vars /\ \A d, e \in Devices, s \in Series : WF_vars(Hear(d, e)) /\ WF_vars(Look(d, s)) /\ WF_vars(Arrive(d))
\* Where you took it off, it stays off, whatever turns up, unless somebody says it's the comic, no earlier than that.
StaysOff == \A d \in Devices, s \in Series : off[d][s] > 0 /\ Goes(d, s) # {} => \E n \in Goes(d, s) : said[d][n].at >= off[d][s]
\* A chapter that's only in another series is never taken for part of this one.
Within == Twin \/ \A d \in Devices : \A p \in points[d] : p[1] \in Of[IF p[2][1] = "best" THEN "best" ELSE "it"]
\* What you say shows at once, and it's only about the series you said it of.
AtOnce == [][\A d \in Devices, s \in Series : LET others == Series \ {s} IN
  /\ Join(d, s) => Goes(d, s)' # {} /\ \A t \in others : Goes(d, t)' \subseteq Goes(d, t)
  /\ Part(d, s) => Goes(d, s)' = {} /\ \A t \in others : Goes(d, t)' = Goes(d, t)]_vars
\* Two devices with the same comics end up saying the same about them.
Agree == <>[](\A d, e \in Devices, s \in Series : called[d] = called[e] /\ has[d] = has[e] => Goes(d, s) = Goes(e, s))
==========================================================================
