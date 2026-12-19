/- One observation is (restart permitted now, milliseconds since the
   preceding observation). The first sample never credits unobserved time.
   This models eligibility for a staged update, not Sparkle's installation. -/
namespace UpdateWindow

abbrev Sample := Bool × Nat
abbrev Window := Option Nat

-- Elapsed time since the first observation of the current idle window.
def observe (window : Window) (sample : Sample) : Window :=
  if sample.1 then
    match window with
    | none => some 0
    | some elapsed => if sample.2 > 2000 then some 0 else some (elapsed + sample.2)
  else none

def ready (window : Window) : Bool := decide (15000 ≤ window.getD 0)

-- Independent specification: count down only intervals with two eligible
-- endpoints and a gap of at most two seconds.
def countdown (prior : Bool × Nat) (sample : Sample) : Bool × Nat :=
  (sample.1, if prior.1 ∧ sample.1 ∧ sample.2 ≤ 2000 then prior.2 - sample.2 else 15000)

def budget (window : Window) : Bool × Nat :=
  (window.isSome, 15000 - window.getD 0)

theorem one_step (window : Window) (sample : Sample) :
    budget (observe window sample) = countdown (budget window) sample := by
  rcases sample with ⟨eligible, dt⟩
  cases eligible <;> cases window <;> simp [budget, observe, countdown]
  split <;> split <;> simp_all <;> omega

theorem all_steps (samples : List Sample) (window : Window) :
    budget (samples.foldl observe window) = samples.foldl countdown (budget window) := by
  induction samples generalizing window with
  | nil => rfl
  | cons sample tail ih => rw [List.foldl_cons, ih, one_step, List.foldl_cons]

theorem restart_iff (samples : List Sample) :
    ready (samples.foldl observe none) = true ↔
    (samples.foldl countdown (false, 15000)).2 = 0 := by
  change _ ↔ (samples.foldl countdown (budget none)).2 = 0
  rw [← all_steps]
  simp [ready, budget, Nat.sub_eq_zero_iff_le]

theorem interrupted (w : Window) (s : Sample) (h : s.1 = false ∨ s.2 > 2000) :
    ready (observe w s) = false := by
  rcases h with h | h
  · simp [ready, observe, h]
  · cases w <;> simp [ready, observe, h] <;> split <;> decide

def trace (w : Window) : List Sample → List (Nat × Bool)
  | [] => []
  | s :: tail =>
    let next := observe w s
    (next.getD 0, ready next) :: trace next tail

def replay := trace none

end UpdateWindow

#print axioms UpdateWindow.restart_iff
#print axioms UpdateWindow.interrupted
