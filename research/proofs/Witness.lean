/-!
`Witness.tla` gives the case of three signatures out of four with one dishonest witness.
Here the roster and threshold can be any size. Each witness has one place on the roster.
-/
namespace Ferry.Witness

variable {W : Type} (left right crooked : W → Bool)

/-- Only a dishonest witness could sign both of two different versions. Count each signature once. -/
theorem tally (both : ∀ w, left w → right w → crooked w) (roster : List W) :
    roster.countP left + roster.countP right ≤ roster.length + roster.countP crooked := by
  induction roster with
  | nil => simp
  | cons w ws ih =>
    have h := both w
    simp only [List.countP_cons, List.length_cons]
    cases l : left w <;> cases r : right w <;> cases c : crooked w <;>
      simp [l, r, c] at h ⊢ <;> omega

theorem one_truth {Version : Type} (signed : Version → W → Bool)
    (honest : ∀ w a b, signed a w → signed b w → a = b ∨ crooked w)
    (roster : {xs : List W // xs.Nodup}) (need : Nat)
    (enough : roster.val.length + roster.val.countP crooked < 2 * need)
    (a b : Version) (first : need ≤ roster.val.countP (signed a)) (second : need ≤ roster.val.countP (signed b)) :
    a = b := by
  apply Classical.byContradiction
  intro differ
  have bound := tally (signed a) (signed b) crooked
    (fun w l r => (honest w a b l r).resolve_left differ) roster.val
  omega

end Ferry.Witness
#print axioms Ferry.Witness.one_truth
