/-!
Local continuation after decoding. Run with Lean 4.37.1.

A release identifies an edition. Place denotes the existing compact location inside it.
A selection refines that location. An activity adds intent. A checkpoint stores what a
window needs to rebuild a view, omitting gestures, geometry and pending commands.

This model assumes validated anchors, an exact local availability decision, atomic
revision comparisons and monotonically increasing revisions without wrap or reuse.
It does not prove the codec, file durability, resolver, UI or recipient authentication.
-/
namespace Ferry.Continuation

abbrev Bytes := List UInt8
structure Anchor where
  release : Bytes
  place : Bytes
  selection : Option Bytes

inductive Intent where
  | read
  | preview
  | compare (other : Anchor)
  | draft (privateReference : Nat)

structure Activity where
  primary : Anchor
  intent : Intent

structure Window where
  activity : Activity
  layout : Nat
  gesture : Option Nat

/-- CO01. Changing layout and dropping a transient gesture preserve the meaningful view. -/
def equivalent (a b : Window) : Prop := a.activity = b.activity

inductive Checkpoint where
  | v1 (release place : Bytes) (intent : Intent)
  | v2 (anchor : Anchor) (intent : Intent)
  | unknown (original : Bytes)

def save (w : Window) := Checkpoint.v2 w.activity.primary w.activity.intent

def migrate : Checkpoint → Checkpoint
  | .v1 r p i => .v2 ⟨r, p, none⟩ i
  | c => c

/-- CO03. A second migration has no effect, including on opaque future data. -/
theorem migration_stable (c : Checkpoint) : migrate (migrate c) = migrate c := by
  cases c <;> rfl

def available (here : Anchor → Bool) (a : Activity) : Bool :=
  here a.primary && match a.intent with
    | .compare other => here other
    | _ => true

inductive View where
  | openWindow (w : Window)
  | unavailable (original : Checkpoint)

def resolve (here : Anchor → Bool) (layout : Nat) (c : Checkpoint) : View :=
  match migrate c with
  | .v2 anchor intent =>
    if available here ⟨anchor, intent⟩ then .openWindow ⟨⟨anchor, intent⟩, layout, none⟩
    else .unavailable c
  | _ => .unavailable c

theorem round_trip (w : Window) (here : Anchor → Bool) (layout : Nat)
    (ok : available here w.activity = true) :
    ∃ w', resolve here layout (save w) = .openWindow w' ∧ equivalent w' w := by
  exact ⟨⟨w.activity, layout, none⟩, by simp [resolve, save, migrate, ok], rfl⟩

theorem missing_target (w : Window) (here : Anchor → Bool) (layout : Nat)
    (missing : available here w.activity = false) :
    resolve here layout (save w) = .unavailable (save w) := by
  simp [resolve, save, migrate, missing]

theorem old_restore (r p : Bytes) (i : Intent) (here : Anchor → Bool) (layout : Nat)
    (ok : available here ⟨⟨r, p, none⟩, i⟩ = true) :
    resolve here layout (.v1 r p i) = .openWindow ⟨⟨⟨r, p, none⟩, i⟩, layout, none⟩ := by
  simp [resolve, migrate, ok]

/-- A closed window keeps its revision even after its checkpoint is discarded. -/
structure Slot where
  revision : Nat
  checkpoint : Option Checkpoint

abbrev Windows := Nat → Slot

structure Write where
  key : Nat
  basedOn : Nat
  checkpoint : Option Checkpoint

def writable : Option Checkpoint → Bool
  | some (.unknown _) => false
  | _ => true

def commit (ws : Windows) (w : Write) : Windows :=
  if (ws w.key).revision = w.basedOn ∧ writable (ws w.key).checkpoint then
    fun k => if k = w.key then ⟨w.basedOn + 1, w.checkpoint⟩ else ws k
  else ws

theorem other_window (ws : Windows) (w : Write) (k : Nat) (other : k ≠ w.key) :
    commit ws w k = ws k := by
  unfold commit
  split <;> simp [other]

theorem same_window (ws : Windows) (w : Write) :
    commit ws w w.key = if (ws w.key).revision = w.basedOn ∧ writable (ws w.key).checkpoint then
      ⟨w.basedOn + 1, w.checkpoint⟩ else ws w.key := by
  unfold commit
  split <;> simp

theorem distinct_saves_commute (ws : Windows) (a b : Write) (apart : a.key ≠ b.key) :
    commit (commit ws a) b = commit (commit ws b) a := by
  funext k
  by_cases atA : k = a.key
  · subst k
    rw [other_window _ b _ apart]
    rw [same_window, same_window, other_window _ b _ apart]
  · rw [other_window _ a _ atA]
    by_cases atB : k = b.key
    · subst k
      rw [same_window, same_window, other_window _ a _ apart.symm]
    · rw [other_window _ b _ atB, other_window _ a _ atA, other_window _ b _ atB]

theorem committed_round_trip (ws : Windows) (k : Nat) (w : Window)
    (live : writable (ws k).checkpoint = true) (here : Anchor → Bool) (layout : Nat)
    (ok : available here w.activity = true) :
    let written := commit ws ⟨k, (ws k).revision, some (save w)⟩
    ∃ w', (written k).checkpoint.map (resolve here layout) = some (.openWindow w') ∧ equivalent w' w := by
  obtain ⟨next, found, same⟩ := round_trip w here layout ok
  exact ⟨next, by simp [commit, live, found], same⟩

theorem unknown_read_only (ws : Windows) (w : Write) (original : Bytes)
    (future : (ws w.key).checkpoint = some (.unknown original)) :
    commit ws w = ws := by
  simp [commit, future, writable]

theorem revision_forward (ws : Windows) (w : Write) (k : Nat) :
    (ws k).revision ≤ (commit ws w k).revision := by
  by_cases same : k = w.key
  · subst k
    unfold commit
    split
    · rename_i accepted
      simp [accepted.1]
    · exact Nat.le_refl _
  · simp [other_window ws w k same]

theorem many_forward (ws : Windows) (writes : List Write) (k : Nat) :
    (ws k).revision ≤ (writes.foldl commit ws k).revision := by
  induction writes generalizing ws with
  | nil => exact Nat.le_refl _
  | cons w more ih => exact Nat.le_trans (revision_forward ws w k) (ih (commit ws w))

/-- CO05. Closing invalidates every old writer, even after arbitrary interleaved
saves and reopens. A new, authorised save is a separate decision. -/
theorem no_stale_revival (ws : Windows) (old : Write) (writes : List Write)
    (live : writable (ws old.key).checkpoint = true)
    (stale : old.basedOn ≤ (ws old.key).revision) :
    let close : Write := ⟨old.key, (ws old.key).revision, none⟩
    let closed := commit ws close
    (closed old.key).checkpoint = none ∧
      commit (writes.foldl commit closed) old = writes.foldl commit closed := by
  intro close closed
  have cleared : closed old.key = ⟨(ws old.key).revision + 1, none⟩ := by
    simp [closed, close, commit, live]
  refine ⟨by rw [cleared], ?_⟩
  have later := many_forward closed writes old.key
  rw [cleared] at later
  have different : (writes.foldl commit closed old.key).revision ≠ old.basedOn := by
    simp only at later
    omega
  simp [commit, different]

/-- CO04. Apply Sync.lean's records_agree to the accepted replicated facts only.
After edits stop, each device must eventually receive the same changes or equivalent
latest snapshots (snapshot_suffices), including removals. No delivery is assumed for
window checkpoints. Here Fact can be instantiated with Ferry.Fact. -/
structure Device (Fact : Type) where
  windows : Windows
  facts : List Fact
  drafts : Nat → Option Bytes
  view : View

variable {Fact : Type}

def localSave (d : Device Fact) (w : Write) : Device Fact :=
  { d with windows := commit d.windows w }

theorem no_sync_input (d : Device Fact) (writes : List Write) :
    (writes.foldl localSave d).facts = d.facts := by
  induction writes generalizing d with
  | nil => rfl
  | cons w more ih => exact ih (localSave d w)

/-- Instantiate agree with Ferry.records_agree and merge with Ferry.remember.
The local histories can differ in length, content, key ordering and revisions. -/
theorem independent_convergence {Table : Type} (merge : List Fact → Table)
    (agree : ∀ one two, (∀ f, f ∈ one ↔ f ∈ two) → merge one = merge two)
    (a b : Device Fact) (left right : List Write) (delivered : ∀ f, f ∈ a.facts ↔ f ∈ b.facts) :
    merge (left.foldl localSave a).facts = merge (right.foldl localSave b).facts := by
  rw [no_sync_input, no_sync_input]
  exact agree a.facts b.facts delivered

/-- CO06. The caller chooses a recipient and a primary anchor. No serializer
receives a device, other edition, draft reference or intent. -/
structure Projection where
  recipient : Bytes
  primary : Anchor

def project (recipient : Bytes) (w : Window) : Projection :=
  ⟨recipient, w.activity.primary⟩

theorem private_changes_invisible (encode : Projection → Bytes) (recipient : Bytes)
    (a b : Window) (same : a.activity.primary = b.activity.primary) :
    encode (project recipient a) = encode (project recipient b) := by
  simp [project, same]

inductive Command where
  | post | share | pair | download | purchase | delete | permission | navigate | markRead | writeDraft

/-- Wake replaces a view in place. Nothing from a confirmation dialog is replayed. -/
def wake (here : Anchor → Bool) (layout : Nat) (c : Checkpoint) (d : Device Fact) :
    Device Fact × List Command := ({d with view := resolve here layout c}, [])

theorem wake_twice (here : Anchor → Bool) (layout : Nat) (c : Checkpoint) (d : Device Fact) :
    wake here layout c (wake here layout c d).1 = wake here layout c d := rfl

theorem wake_safe (here : Anchor → Bool) (layout : Nat) (c : Checkpoint) (d : Device Fact) :
    let result := wake here layout c d
    result.2 = [] ∧ result.1.windows = d.windows ∧ result.1.facts = d.facts ∧
    result.1.drafts = d.drafts := ⟨rfl, rfl, rfl, rfl⟩

/-- CO02. The public projection is decoded separately from the app's page-link
callback. Both give the reader only a preview of the validated primary anchor.
A recipient match is not an authority check. -/
def receive (expected : Bytes) (p : Projection) : Option Checkpoint :=
  if p.recipient = expected then some (.v2 p.primary .preview) else none

theorem receive_preview (to : Bytes) (w : Window) (here : Anchor → Bool) (layout : Nat)
    (found : here w.activity.primary = true) :
    (receive to (project to w)).map (resolve here layout) =
      some (.openWindow ⟨⟨w.activity.primary, .preview⟩, layout, none⟩) := by
  simp [receive, project, resolve, migrate, available, found]

/-- Successful openLinked completions, after local resolution. copyScreen is
some active_screen exactly when Copy is on top. pending is linked_screen.
Only a fresh user request can arm another callback. Keep the command history
so a second navigation to an identical view is observable. -/
structure Link (Fact : Type) where
  device : Device Fact
  copyScreen : Option Nat
  pending : Option Nat
  opening : Nat
  history : List Command

def completeLink (layout : Nat) (s : Link Fact) (target : Anchor) : Link Fact :=
  if s.pending.isSome ∧ s.pending = s.copyScreen then
    let next : View := .openWindow ⟨⟨target, .preview⟩, layout, none⟩
    ⟨{ s.device with view := next }, none, none, s.opening + 1, .navigate :: s.history⟩
  else s

/-- Completion on the wrong screen or after consumption cannot move the reader,
including after returning to Copy without making a new request. -/
theorem inactive_link (layout : Nat) (s : Link Fact) (later : List Anchor)
    (inactive : s.pending = none ∨ s.pending ≠ s.copyScreen) :
    later.foldl (completeLink layout) s = s := by
  induction later with
  | nil => rfl
  | cons first rest ih =>
    have skip : completeLink layout s first = s := by
      rcases inactive with empty | different <;> simp_all [completeLink]
    rw [List.foldl_cons, skip, ih]

/-- One current completion followed by any number of repeated or stale results
opens the first preview exactly once and preserves all durable state. -/
theorem link_once (layout screen : Nat) (s : Link Fact) (first : Anchor) (later : List Anchor)
    (current : s.copyScreen = some screen) (requested : s.pending = some screen) :
    (first :: later).foldl (completeLink layout) s =
      ⟨{ s.device with view := .openWindow ⟨⟨first, .preview⟩, layout, none⟩ },
       none, none, s.opening + 1, .navigate :: s.history⟩ := by
  rw [List.foldl_cons, inactive_link layout _ later (Or.inl (by simp [completeLink, requested, current]))]
  simp [completeLink, current, requested]

end Ferry.Continuation

#print axioms Ferry.Continuation.round_trip
#print axioms Ferry.Continuation.missing_target
#print axioms Ferry.Continuation.old_restore
#print axioms Ferry.Continuation.migration_stable
#print axioms Ferry.Continuation.other_window
#print axioms Ferry.Continuation.committed_round_trip
#print axioms Ferry.Continuation.distinct_saves_commute
#print axioms Ferry.Continuation.independent_convergence
#print axioms Ferry.Continuation.unknown_read_only
#print axioms Ferry.Continuation.no_stale_revival
#print axioms Ferry.Continuation.no_sync_input
#print axioms Ferry.Continuation.private_changes_invisible
#print axioms Ferry.Continuation.wake_twice
#print axioms Ferry.Continuation.wake_safe
#print axioms Ferry.Continuation.receive_preview
#print axioms Ferry.Continuation.inactive_link
#print axioms Ferry.Continuation.link_once
