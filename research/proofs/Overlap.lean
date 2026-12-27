/-!
Why checking neighbours is enough in `core/src/archive/read.rs`. Kani checks two spans in the Rust code.
Here the number of spans and the size of an offset are arbitrary. The bound is the largest representable
offset, so only smaller offsets can name a byte of a file whose length fits.
-/
namespace Ferry.Archive

structure Span where
  start : Nat
  size : Nat

def inside (x : Span) (byte : Nat) := x.start ≤ byte ∧ byte < x.start + x.size

/-- The adjacent checks passed, using the same saturated addition as the reader. -/
def fits (bound : Nat) (x y : Span) := min (x.start + x.size) bound ≤ y.start

def neighbours (bound : Nat) : List Span → Prop
  | x :: y :: xs => fits bound x y ∧ neighbours bound (y :: xs)
  | _ => True

/-- Every earlier span ends before or at every later start. Even an empty span between them can't hide an overlap. -/
theorem all_pairs (bound : Nat) (xs : List Span) (ok : neighbours bound xs) :
    xs.Pairwise (fits bound) := by
  induction xs with
  | nil => exact .nil
  | cons x xs ih =>
    cases xs with
    | nil => simp
    | cons y ys =>
      obtain ⟨near, rest⟩ := show fits bound x y ∧ neighbours bound (y :: ys) from ok
      have tail := ih rest
      refine .cons ?_ tail
      intro z member
      rcases List.mem_cons.mp member with same | later
      · exact same.symm ▸ near
      · have next := (List.pairwise_cons.mp tail).1 z later
        unfold fits at *
        omega

theorem no_shared_byte (bound : Nat) (xs : List Span) (ok : neighbours bound xs)
    (byte : Nat) (valid : byte < bound) :
    xs.Pairwise (fun x y => ¬ (inside x byte ∧ inside y byte)) := by
  apply (all_pairs bound xs ok).imp
  intro x y gap both
  unfold fits at gap
  unfold inside at both
  omega

end Ferry.Archive
#print axioms Ferry.Archive.no_shared_byte
