/- Poppo reuses two windows. Activating a window that cannot follow the user
   may bring its previous desktop forward. Model that failure conservatively.
   macOS controls actual placement. The WebKit tests check the window flags
   and the tab restored by the panel. -/
namespace SettingsSpace

-- (Space ID, full screen). IDs are arbitrary, including different displays.
abbrev Space := Nat × Bool
-- (moveToActiveSpace, fullScreenAuxiliary)
abbrev Policy := Bool × Bool

def destination (p : Policy) (current previous : Space) : Space :=
  if p.1 && (!current.2 || p.2) then current else previous

-- The old behavior can be invisible in tests that always open on one desktop.
theorem follows_iff (p : Policy) :
    (∀ current previous, destination p current previous = current) ↔
    p = (true, true) := by
  constructor
  · intro h
    have witness := h (1, true) (0, false)
    rcases p with ⟨move, auxiliary⟩
    cases move <;> cases auxiliary <;> simp_all [destination]
  · rintro rfl current previous
    simp [destination]

inductive Tab where
  | timer | rex | history
  deriving DecidableEq

structure Rules where
  panel : Policy
  settings : Policy
  onReturn : Tab → Tab

def safe (r : Rules) : Bool :=
  r.panel == (true, true) && r.settings == (true, true) &&
  r.onReturn .timer == .timer && r.onReturn .rex == .rex &&
  r.onReturn .history == .history

structure State where
  active : Space
  panelHome : Space
  settingsHome : Space
  tab : Tab

inductive Event where
  | userSwitch (space : Space)
  | selectTab (tab : Tab)
  | openSettings
  | returnToPanel

def step (r : Rules) (s : State) : Event → State
  | .userSwitch space => { s with active := space }
  | .selectTab tab => { s with tab }
  | .openSettings =>
    let space := destination r.settings s.active s.settingsHome
    { s with active := space, settingsHome := space }
  | .returnToPanel =>
    let space := destination r.panel s.active s.panelHome
    { s with active := space, panelHome := space, tab := r.onReturn s.tab }

-- Independent reference: only the user's explicit choices affect the view.
def userView (v : Space × Tab) : Event → Space × Tab
  | .userSwitch space => (space, v.2)
  | .selectTab tab => (v.1, tab)
  | _ => v

def view (s : State) := (s.active, s.tab)

theorem one_step (r : Rules) (ok : safe r = true) (s : State) (e : Event) :
    view (step r s e) = userView (view s) e := by
  simp only [safe, Bool.and_eq_true, beq_iff_eq] at ok
  obtain ⟨⟨⟨⟨hp, hs⟩, ht⟩, hr⟩, hh⟩ := ok
  have restore : r.onReturn s.tab = s.tab := by
    cases s.tab <;> assumption
  cases e <;> simp [view, step, userView, (follows_iff _).mpr hp,
    (follows_iff _).mpr hs, restore]

-- Any number of reopens, including user switches while Settings is visible.
theorem all_steps (r : Rules) (ok : safe r = true) (s : State) (events : List Event) :
    view (events.foldl (step r) s) = events.foldl userView (view s) := by
  induction events generalizing s with
  | nil => rfl
  | cons e es ih => rw [List.foldl_cons, ih, one_step r ok, List.foldl_cons]

-- The old window policy and the unconditional Timer redirect both fail.
example : destination (false, false) (5, false) (2, false) ≠ (5, false) := by decide
example : safe ⟨(true, true), (true, true), fun _ => .timer⟩ = false := by decide

end SettingsSpace

#print axioms SettingsSpace.follows_iff
#print axioms SettingsSpace.all_steps
