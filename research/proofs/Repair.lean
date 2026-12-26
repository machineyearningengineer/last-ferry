/-!
Safety of the forwarding copies in `Repair.tla`. A withdrawal stops passing a work on.
These are not the reader's personal files. The temporal checks for eventual recovery and
retirement under fair scheduling remain in the finite TLA+ model.

Project a run onto each ferry. Other ferries' steps leave it alone. We allow more starts and
failures than the model, so neither safety argument depends on a particular repair schedule.
-/
namespace Ferry.Repair

structure State where
  stored : Bool
  pending : Bool
  failed : Bool
  seen : Bool

inductive Event where
  | lose | start | finish | learn

def step (s : State) : Event → State
  | .lose => { s with failed := true, stored := false, pending := false }
  | .start => { s with pending := true }
  | .finish => { s with stored := s.stored || (s.pending && !s.seen), pending := false }
  | .learn => { s with seen := true, stored := false }

/-- Even a repair already under way when the notice arrived cannot put the work back. -/
theorem stays_retired (events : List Event) (s : State) (seen : s.seen) (gone : s.stored = false) :
    (events.foldl step s).seen ∧ (events.foldl step s).stored = false := by
  induction events generalizing s with
  | nil => exact ⟨seen, gone⟩
  | cons e es ih =>
    rw [List.foldl_cons]
    apply ih <;> cases e <;> simp [step, seen, gone]

theorem no_resurrection (before after : List Event) (s : State) :
    ((before ++ .learn :: after).foldl step s).stored = false := by
  rw [List.foldl_append, List.foldl_cons]
  exact (stays_retired after (step (before.foldl step s) .learn) rfl rfl).2

def initial (hasCopy : Bool) : State := ⟨hasCopy, false, false, false⟩

theorem survives (events : List Event) (live : Event.learn ∉ events)
    (s : State) (had : s.stored ∨ s.failed) :
    (events.foldl step s).stored ∨ (events.foldl step s).failed := by
  induction events generalizing s with
  | nil => exact had
  | cons e es ih =>
    rw [List.foldl_cons]
    apply ih (fun h => live (List.mem_cons_of_mem _ h))
    cases e with
    | lose => exact .inr rfl
    | start => exact had
    | learn => exact False.elim (live (List.mem_cons.mpr (.inl rfl)))
    | finish =>
      rcases had with h | h
      · exact .inl (by simp [step, h])
      · exact .inr h

/-- Before withdrawal, each lost original is accounted for by a failed ferry. In particular
three original copies and at most one failure leave at least two, as in `Readable`. -/
theorem readable {Node : Type} (nodes : List Node) (had : Node → Bool)
    (events : Node → List Event) (live : ∀ n, Event.learn ∉ events n) :
    nodes.countP had ≤ nodes.countP (fun n => ((events n).foldl step (initial (had n))).stored)
      + nodes.countP (fun n => ((events n).foldl step (initial (had n))).failed) := by
  induction nodes with
  | nil => simp
  | cons n ns ih =>
    have keep (h : had n) := survives (events n) (live n) (initial (had n)) (.inl h)
    simp only [List.countP_cons]
    split <;> split <;> split <;> first | omega | grind

end Ferry.Repair
#print axioms Ferry.Repair.no_resurrection
#print axioms Ferry.Repair.readable
