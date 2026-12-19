/- A single tracked Rex record with auto-start enabled. The caller has
   settled any elapsed deadline. Times are integer milliseconds. A report
   is either an end-of-turn or a Working update with a known timestamp.
   Untimed process launches and wall-clock corrections are outside this model. -/
namespace RexStart

inductive Phase where
  | idle | focus | paused | rest | review | flow
  deriving DecidableEq

structure Timer where
  phase : Phase
  lastEnd : Int
  deriving DecidableEq

structure State where
  timer : Timer
  working : Bool
  deriving DecidableEq

inductive Report where
  | done
  | working (atMs : Int)

def report (s : State) (e : Report) : State :=
  match e with
  | .done => { s with working := false }
  | .working atMs =>
    if s.timer.phase = .idle ∧ s.working = false ∧ s.timer.lastEnd < atMs then
      ⟨⟨.focus, s.timer.lastEnd⟩, true⟩
    else { s with working := true }

def stop (s : State) (endMs : Int) : State :=
  ⟨⟨.idle, endMs⟩, s.working⟩

def old (cutoff : Int) : Report → Prop
  | .done => True
  | .working atMs => atMs ≤ cutoff

-- An arbitrary stream cannot replace a running timer, a pause or a break.
theorem protected_timer (events : List Report) (s : State) (h : s.timer.phase ≠ .idle) :
    (events.foldl report s).timer = s.timer := by
  induction events generalizing s with
  | nil => rfl
  | cons e es ih =>
    have unchanged : (report s e).timer = s.timer := by
      cases e <;> simp [report, h]
    rw [List.foldl_cons, ih _ (by rwa [unchanged]), unchanged]

-- Delayed reports may be duplicated, reordered or interleaved with Done.
theorem old_reports (events : List Report) (s : State)
    (h : ∀ e ∈ events, old s.timer.lastEnd e) :
    (events.foldl report s).timer = s.timer := by
  induction events generalizing s with
  | nil => rfl
  | cons e es ih =>
    have unchanged : (report s e).timer = s.timer := by
      have head := h e (by simp)
      cases e with
      | done => rfl
      | working atMs =>
        change atMs ≤ s.timer.lastEnd at head
        have notNew : ¬ s.timer.lastEnd < atMs := by omega
        simp [report, notNew]
    rw [List.foldl_cons, ih _ (by
      rw [unchanged]
      exact fun r hr => h r (List.mem_cons_of_mem _ hr)), unchanged]

theorem stop_survives_replay (s : State) (endMs : Int) (events : List Report)
    (h : ∀ e ∈ events, old endMs e) :
    (events.foldl report (stop s endMs)).timer = ⟨.idle, endMs⟩ :=
  old_reports events (stop s endMs) h

-- Even a newer progress timestamp is not a new turn.
theorem progress_after_stop (endMs : Int) (updates : List Int) :
    ((updates.map Report.working).foldl report ⟨⟨.idle, endMs⟩, true⟩) =
      ⟨⟨.idle, endMs⟩, true⟩ := by
  induction updates with
  | nil => rfl
  | cons t ts ih => simpa [report] using ih

-- Safety must not be satisfied by a timer which never starts.
theorem fresh_turn (s : State) (endMs atMs : Int) (h : endMs < atMs) (tail : List Report) :
    (tail.foldl report (report (report (stop s endMs) .done) (.working atMs))).timer =
      ⟨.focus, endMs⟩ := by
  simp only [stop, report, h, and_self, ite_true]
  exact protected_timer tail _ (by simp)

-- The optional post-break policy has already settled the deadline and
-- restricted observations to tracked panes. A nonempty partial sample is
-- sufficient. Neither a launch alone nor an unavailable host supplies work.
structure Observation where
  now : Int
  active : Nat
  incomplete : Bool

def confirm (started : Option Int) (sample : Observation) : Option Int :=
  match started with
  | some atMs => some atMs
  | none => if sample.active > 0 then some sample.now else none

theorem wait_without_work (samples : List Observation)
    (h : ∀ s ∈ samples, s.active = 0) :
    samples.foldl confirm none = none := by
  induction samples with
  | nil => rfl
  | cons s ss ih =>
    have head := h s (by simp)
    simpa [confirm, head] using ih (fun x hx => h x (List.mem_cons_of_mem _ hx))

theorem first_confirmation_only (before after : List Observation) (s : Observation)
    (h : ∀ x ∈ before, x.active = 0) (active : s.active > 0) :
    (before ++ s :: after).foldl confirm none = some s.now := by
  rw [List.foldl_append, wait_without_work before h, List.foldl_cons]
  have start : confirm none s = some s.now := by simp [confirm, active]
  rw [start]
  induction after with
  | nil => rfl
  | cons head tail ih => exact ih

-- Adapter for the concrete operations in quint/rex_start.qnt. The second
-- input is the actual report time (or the control action time), never the
-- expected decision. Compare the phase, start result and cutoff after each input.
def input (s : State) (code : Nat) (atMs : Int) : State :=
  match code with
  | 1 => if s.timer.phase = .idle then { s with timer.phase := .focus } else s
  | 2 => if s.timer.phase = .focus then { s with timer.phase := .paused } else s
  | 3 => if s.timer.phase = .paused then { s with timer.phase := .focus } else s
  | 4 => if s.timer.phase = .idle then s else stop s atMs
  | 5 => if s.timer.phase = .focus ∨ s.timer.phase = .paused then
           { s with timer := ⟨.rest, atMs⟩ } else s
  | 6 => report s .done
  | _ => report s (.working atMs)

def trace (s : State) : List (Nat × Int) → List (Nat × Bool × Int)
  | [] => []
  | (code, atMs) :: tail =>
    let next := input s code atMs
    let started := decide (code ≥ 7 ∧ s.timer.phase = .idle ∧ next.timer.phase = .focus)
    let phase := match next.timer.phase with
      | .idle => 0 | .focus => 1 | .paused => 2 | .rest => 3 | .review => 4 | .flow => 5
    (phase, started, next.timer.lastEnd) :: trace next tail

def replay := trace ⟨⟨.idle, 0⟩, false⟩

end RexStart

#print axioms RexStart.protected_timer
#print axioms RexStart.stop_survives_replay
#print axioms RexStart.progress_after_stop
#print axioms RexStart.fresh_turn
#print axioms RexStart.first_confirmation_only
