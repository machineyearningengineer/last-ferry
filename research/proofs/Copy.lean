/-!
Why a copy can come from anybody, in any order, and still be exactly what was published.

`core/src/crowd.rs` and `engine/src/crowd.rs` do this for real. These proofs are about the idea, for any number of pages of
any size. The tests in `core/laws` and `ferry/arrive.test.mjs` are what tie the programs to it.

Run it with `lean research/proofs/Copy.lean`. Successful checks report the axioms used by the proofs.
-/
namespace Ferry
variable {Bytes Print : Type} [DecidableEq Print]

/-- What's here of one release: a place for each page, empty until it arrives. -/
abbrev Here (Bytes : Type) := Nat → Option Bytes

/-- Something arrives and says it's page `n`. It's kept if its print is the one on the signed list. Who sent it isn't
even written down, because it changes nothing. -/
def arrive (print : Bytes → Print) (list : Nat → Print) (here : Here Bytes) (came : Nat × Bytes) : Here Bytes :=
  fun n => if n = came.1 ∧ print came.2 = list n then some came.2 else here n

/-- Everything that ever arrives, one after another. -/
def copy (print : Bytes → Print) (list : Nat → Print) (came : List (Nat × Bytes)) : Here Bytes :=
  came.foldl (arrive print list) (fun _ => none)

/-- The one thing we take on trust: nobody can find other bytes with the same SHA-256 as a real page. -/
def NoClash (print : Bytes → Print) (real : Nat → Bytes) : Prop := ∀ n b, print b = print (real n) → b = real n

section
variable (print : Bytes → Print) (real : Nat → Bytes) (safe : NoClash print real)
include safe

theorem arrive_right (here : Here Bytes) (came : Nat × Bytes) (n : Nat) (b : Bytes)
    (before : here n = some b → b = real n) :
    arrive print (print ∘ real) here came n = some b → b = real n := by
  unfold arrive
  split
  · next h => intro e; cases e; exact safe n _ h.2
  · exact before

theorem fold_right (came : List (Nat × Bytes)) (here : Here Bytes) (n : Nat)
    (before : ∀ b, here n = some b → b = real n) (b : Bytes) :
    came.foldl (arrive print (print ∘ real)) here n = some b → b = real n := by
  induction came generalizing here with
  | nil => exact before b
  | cons c rest ih => exact ih _ (fun b => arrive_right print real safe here c n b (before b))

/-- **Only what was published.** Whatever arrives, from whoever, in any order and as often as they like, a page that's
here is the real one. -/
theorem only_what_was_published (came : List (Nat × Bytes)) (n : Nat) (b : Bytes) :
    copy print (print ∘ real) came n = some b → b = real n :=
  fold_right print real safe came _ n (by simp) b

theorem fold_keeps (came : List (Nat × Bytes)) (here : Here Bytes) (n : Nat) (h : here n = some (real n)) :
    came.foldl (arrive print (print ∘ real)) here n = some (real n) := by
  induction came generalizing here with
  | nil => exact h
  | cons c rest ih =>
    apply ih; unfold arrive
    split
    · next w => rw [safe n _ w.2]
    · exact h

theorem fold_arrives (came : List (Nat × Bytes)) (here : Here Bytes) (n : Nat) (h : (n, real n) ∈ came) :
    came.foldl (arrive print (print ∘ real)) here n = some (real n) := by
  induction came generalizing here with
  | nil => cases h
  | cons c rest ih =>
    cases List.mem_cons.mp h with
    | inl e => exact fold_keeps print real safe rest _ n (by subst e; simp [arrive])
    | inr m => exact ih _ m

/-- **One good copy is enough.** If the real page arrives once, it's here at the end, whatever else arrives. -/
theorem one_good_copy_is_enough (came : List (Nat × Bytes)) (n : Nat) (h : (n, real n) ∈ came) :
    copy print (print ∘ real) came n = some (real n) :=
  fold_arrives print real safe came _ n h

/-- **Nothing else is remembered.** Two copies that were sent the same real pages end up the same, whatever the order,
the repeats, the liars or the people. So there's no history to keep, and nothing to put right after a crash. -/
theorem order_doesnt_matter (one two : List (Nat × Bytes)) (n : Nat)
    (same : (n, real n) ∈ one ↔ (n, real n) ∈ two) :
    copy print (print ∘ real) one n = copy print (print ∘ real) two n := by
  have miss : ∀ (came : List (Nat × Bytes)) (here : Here Bytes), (n, real n) ∉ came →
      came.foldl (arrive print (print ∘ real)) here n = here n := by
    intro came
    induction came with
    | nil => intros; rfl
    | cons c rest ih =>
      intro here out
      rw [List.foldl_cons, ih _ (fun m => out (List.mem_cons_of_mem _ m))]
      unfold arrive
      split
      · next w =>
        have e := safe n _ w.2
        exact absurd (List.mem_cons.mpr (.inl (by rw [← e, w.1]))) out
      · rfl
  by_cases h : (n, real n) ∈ one
  · rw [one_good_copy_is_enough print real safe one n h, one_good_copy_is_enough print real safe two n (same.mp h)]
  · unfold copy; rw [miss one _ h, miss two _ (fun m => h (same.mpr m))]
end

/-- **Carry on from any byte, from anybody.** The first `k` bytes of one copy and the rest of another make the page. -/
theorem carry_on (one two page : List UInt8) (k : Nat) (a : one = page) (b : two = page) :
    one.take k ++ two.drop k = page := by
  rw [a, b, List.take_append_drop]

/-- What a key's notice says. -/
structure Notice (Print : Type) where
  number : Nat
  list : Print

/-- `verdict::follows` in the core: never older, and never two lists with one number. -/
def follows (seen now : Notice Print) : Prop := seen.number ≤ now.number ∧ (seen.number = now.number → seen.list = now.list)

/-- What somebody believes after seeing `now`. -/
def believe (seen now : Notice Print) [Decidable (follows seen now)] : Notice Print := if follows seen now then now else seen

omit [DecidableEq Print] in
/-- **Never back.** However many notices arrive, the number never goes down, and a number never changes its meaning. -/
theorem never_back [∀ a b : Notice Print, Decidable (follows a b)] (came : List (Notice Print)) (seen : Notice Print) :
    follows seen (came.foldl (fun s n => believe s n) seen) := by
  induction came generalizing seen with
  | nil => exact ⟨Nat.le_refl _, fun _ => rfl⟩
  | cons c rest ih =>
    have step : follows seen (believe seen c) := by
      unfold believe; split
      · assumption
      · exact ⟨Nat.le_refl _, fun _ => rfl⟩
    have on := ih (believe seen c)
    refine ⟨Nat.le_trans step.1 on.1, fun e => ?_⟩
    have mid : seen.number = (believe seen c).number := Nat.le_antisymm step.1 (e ▸ on.1)
    exact (step.2 mid).trans (on.2 (mid ▸ e))

end Ferry
#print axioms Ferry.only_what_was_published
#print axioms Ferry.order_doesnt_matter
#print axioms Ferry.never_back
