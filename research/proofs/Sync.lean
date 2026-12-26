/-!
Why your devices end up the same, whatever order they hear things in.

`engine/src/shelf/yours.rs` does this for real: for each fact, the latest change wins. `Sync.tla` checks the clocks, for a
few devices. `Records.tla` checks progress resets and bookmarks. This proof covers merging for any number of records.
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

/- The five fields of an accepted `Fact` in engine/src/shelf/yours.rs. A device can hear changes
   for any key, even a field it has no display for yet. We assume the same string ordering on all
   devices. This models the table, not decoding, the SQLite implementation or its derived indexes. -/
structure FactKey where
  about : List UInt8
  what : String
  spot : Int
  deriving DecidableEq

structure Change where
  value : String
  atTime : Int

instance : Latest Change where
  le a b := a.atTime < b.atTime ∨ (a.atTime = b.atTime ∧ a.value ≤ b.value)
  dec _ _ := inferInstance
  total a b := by
    by_cases h : a.atTime = b.atTime
    · rcases Std.le_total (a := a.value) (b := b.value) with l | r
      · exact .inl (.inr ⟨h, l⟩)
      · exact .inr (.inr ⟨h.symm, r⟩)
    · omega
  trans {a b c} h k := by
    rcases h with h | ⟨h, x⟩ <;> rcases k with k | ⟨k, y⟩
    · exact .inl (by omega)
    · exact .inl (by omega)
    · exact .inl (by omega)
    · exact .inr ⟨h.trans k, Std.le_trans x y⟩
  same {a b} h k := by
    rcases h with h | ⟨h, x⟩ <;> rcases k with k | ⟨k, y⟩
    · omega
    · omega
    · omega
    · cases a; cases b; simp_all; exact Std.le_antisymm x y

abbrev Fact := FactKey × Change
abbrev Table := FactKey → Option Change

def accept (t : Table) (f : Fact) : Table :=
  fun k => if k = f.1 then hear (t k) f.2 else t k

def selected (k : FactKey) (rows : List Fact) : List Change :=
  rows.filterMap fun f => if k = f.1 then some f.2 else none

/-- Folding all the interleaved records gives the same answer at this key as hearing its changes alone. -/
theorem at_key (rows : List Fact) (t : Table) (k : FactKey) :
    rows.foldl accept t k = (selected k rows).foldl hear (t k) := by
  induction rows generalizing t with
  | nil => rfl
  | cons f rest ih =>
    rw [List.foldl_cons, ih]
    by_cases h : k = f.1 <;> simp [selected, accept, h]

def remember (rows : List Fact) : Table := rows.foldl accept (fun _ => none)

/-- Arbitrary field names, spot numbers, different kinds of media, empty strings and ties. -/
theorem records_agree (one two : List Fact) (same_rows : ∀ f, f ∈ one ↔ f ∈ two) :
    remember one = remember two := by
  funext k
  unfold remember
  rw [at_key, at_key]
  apply devices_agree
  intro c
  simp only [selected, List.mem_filterMap, same_rows]

/-- An empty string is a dated change. A late copy of an older page cannot win over it. -/
theorem no_old_value (rows : List Fact) (k : FactKey) (old : Change) (now : Int)
    (later : old.atTime < now) (reset : (k, ⟨"", now⟩) ∈ rows) :
    remember rows k ≠ some old := by
  unfold remember
  rw [at_key]
  apply taken_back_stays_gone _ old ⟨"", now⟩ (Or.inl later)
  · intro eq
    cases eq
    exact Int.lt_irrefl _ later
  · exact List.mem_filterMap.mpr ⟨_, reset, by simp⟩

/-- Unreading a work clears place, done and optionally when. Neither that operation nor replay
    of the reset can change a bookmark, even one for the same chapter at the same time. -/
theorem reset_keeps_marks (batch : List Fact) (t : Table) (chapter : List UInt8) (page : Int)
    (fields : ∀ f ∈ batch, f.1.what ∈ ["place", "done", "when"]) :
    batch.foldl accept t ⟨chapter, "mark", page⟩ = t ⟨chapter, "mark", page⟩ := by
  induction batch generalizing t with
  | nil => rfl
  | cons f rest ih =>
    have diff : (⟨chapter, "mark", page⟩ : FactKey) ≠ f.1 := by
      intro eq
      have which := fields f (by simp)
      rw [← eq] at which
      simp at which
    rw [List.foldl_cons, ih _ (fun g h => fields g (by simp [h]))]
    simp [accept, diff]

theorem selected_mem (k : FactKey) (rows : List Fact) (c : Change) :
    c ∈ selected k rows ↔ (k, c) ∈ rows := by
  induction rows with
  | nil => simp [selected]
  | cons f rest ih =>
    obtain ⟨j, v⟩ := f
    unfold selected at *
    by_cases h : k = j <;> simp [h, ih]

/-- A device sends only the winners from its table (including dated empty strings).
    Putting those into any other history has the same effect as sending every edit. -/
theorem snapshot_suffices (here past sent : List Fact)
    (snapshot : ∀ k c, (k, c) ∈ sent ↔ remember past k = some c) :
    remember (here ++ sent) = remember (here ++ past) := by
  have same_table : remember sent = remember past := by
    funext k
    change sent.foldl accept (fun _ => none) k = _
    rw [at_key]
    cases h : remember past k with
    | none =>
      apply devices_agree _ ([] : List Change)
      intro c
      simp [selected_mem, snapshot, h]
    | some v =>
      apply devices_agree _ [v]
      intro c
      simp [selected_mem, snapshot, h, eq_comm]
  have swap (rows : List Fact) : remember (here ++ rows) = remember (rows ++ here) :=
    records_agree _ _ (by intro f; simp [or_comm])
  rw [swap, swap past]
  unfold remember at *
  simp only [List.foldl_append, same_table]

#print axioms devices_agree
#print axioms taken_back_stays_gone
#print axioms at_key
#print axioms records_agree
#print axioms no_old_value
#print axioms reset_keeps_marks
#print axioms snapshot_suffices
end Ferry
