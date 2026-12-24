/-!
Why your devices end up the same, whatever order they hear things in.

`engine/src/shelf/yours.rs` does this for real: for each fact, the latest change wins. `Sync.tla` checks the clocks, for a
few devices. This is about the merging, for any number of changes and devices.
-/
namespace Ferry

/-- What it takes to say which of two changes is later. A time and then a value is one way. -/
class Latest (C : Type) where
  le : C → C → Prop
  dec : ∀ a b, Decidable (le a b)
  total : ∀ a b, le a b ∨ le b a
  trans : ∀ {a b c}, le a b → le b c → le a c
  same : ∀ {a b}, le a b → le b a → a = b

variable {C : Type} [Latest C]
open Latest
instance (a b : C) : Decidable (le a b) := dec a b

/-- A change arrives. It's kept if it's later than what's here. -/
def hear (here : Option C) (came : C) : Option C :=
  match here with
  | none => some came
  | some was => if le was came then some came else some was

/-- `c` is the latest of everything in `all`. -/
def IsLatest (all : List C) (c : C) : Prop := c ∈ all ∧ ∀ d ∈ all, le d c

theorem hear_latest (came : List C) (past : List C) (here : C) (h : IsLatest past here) :
    ∃ c, came.foldl hear (some here) = some c ∧ IsLatest (past ++ came) c := by
  induction came generalizing past here with
  | nil => exact ⟨here, rfl, by simpa using h⟩
  | cons new rest ih =>
    have step : ∃ c, hear (some here) new = some c ∧ IsLatest (past ++ [new]) c := by
      unfold hear
      by_cases w : le here new
      · refine ⟨new, by simp [w], by simp, fun d m => ?_⟩
        rcases List.mem_append.mp m with m | m
        · exact trans (h.2 d m) w
        · cases List.mem_singleton.mp m; exact (total _ _).elim id id
      · have back := (total here new).resolve_left w
        refine ⟨here, by simp [w], List.mem_append_left _ h.1, fun d m => ?_⟩
        rcases List.mem_append.mp m with m | m
        · exact h.2 d m
        · cases List.mem_singleton.mp m; exact back
    obtain ⟨c, e, l⟩ := step
    simpa [List.foldl_cons, e] using ih _ c l

theorem the_latest_wins (came : List C) (some_came : came ≠ []) :
    ∃ c, came.foldl hear none = some c ∧ IsLatest came c := by
  cases came with
  | nil => exact absurd rfl some_came
  | cons first rest =>
    have one : IsLatest [first] first := ⟨by simp, fun d m => by
      cases List.mem_singleton.mp m; exact (total _ _).elim id id⟩
    exact hear_latest rest [first] first one

/-- **Your devices agree.** Two that heard the same changes hold the same thing, whatever the order, the repeats or who
told them. -/
theorem devices_agree (one two : List C) (same_news : ∀ c, c ∈ one ↔ c ∈ two) :
    one.foldl hear none = two.foldl hear none := by
  by_cases e : one = []
  · have : two = [] := List.eq_nil_iff_forall_not_mem.mpr fun c m => by simpa [e] using (same_news c).mpr m
    simp [e, this]
  · have e' : two ≠ [] := fun n => e (List.eq_nil_iff_forall_not_mem.mpr fun c m => by simpa [n] using (same_news c).mp m)
    obtain ⟨c, hc, lc⟩ := the_latest_wins one e
    obtain ⟨d, hd, ld⟩ := the_latest_wins two e'
    rw [hc, hd, same (ld.2 c ((same_news c).mp lc.1)) (lc.2 d ((same_news d).mpr ld.1))]

/-- **What you took back stays gone.** A change that's later than what it replaced beats it everywhere, even if the old
one is heard again afterwards. -/
theorem taken_back_stays_gone (came : List C) (old new : C) (later : le old new) (differs : old ≠ new) (h : new ∈ came) :
    came.foldl hear none ≠ some old := by
  obtain ⟨c, hc, lc⟩ := the_latest_wins came (List.ne_nil_of_mem h)
  intro e
  rw [hc] at e; cases e
  exact differs (same later (lc.2 new h))

/-- A time, then a value to settle a tie. This is the order the program uses. -/
instance : Latest (Nat × Nat) where
  le a b := a.1 < b.1 ∨ (a.1 = b.1 ∧ a.2 ≤ b.2)
  dec _ _ := inferInstance
  total a b := by omega
  trans h k := by omega
  same {a b} h k := by
    obtain ⟨x, y⟩ := a; obtain ⟨z, w⟩ := b
    simp only at h k
    have : x = z ∧ y = w := by omega
    simp [this]

#print axioms devices_agree
#print axioms taken_back_stays_gone
end Ferry
