/// @check
module verification {
  // Observe a staged update at whole-second intervals. A hidden panel and
  // no timer are both required. 3 represents any gap longer than 2 seconds.
  var idle: bool
  var gap: int
  var credit: int
  var remaining: int

  action init = all {
    idle' = false, gap' = 0, credit' = 0, remaining' = 15,
  }

  action observe(clear: bool, dt: int): bool = all {
    idle' = clear,
    gap' = dt,
    credit' = if (clear and idle and dt <= 2)
      (if (credit + dt >= 15) 15 else credit + dt) else 0,
    // Independent countdown for the required uninterrupted observations.
    remaining' = if (not(clear) or not(idle) or dt > 2) 15
      else (if (remaining <= dt) 0 else remaining - dt),
  }

  action step = {
    nondet clear = Set(true, false).oneOf()
    nondet dt = Set(0, 1, 2, 3).oneOf()
    observe(clear, dt)
  }

  val ready = credit == 15
  /// @check
  val idleWindow = ready == (remaining == 0 and idle and gap <= 2)
  /// @check
  val interrupted = (idle and gap <= 2) or credit == 0

  run boundaryTest = init.then(observe(true, 0))
    .then(observe(true, 2)).then(observe(true, 2)).then(observe(true, 2))
    .then(observe(true, 2)).then(observe(true, 2)).then(observe(true, 2))
    .then(observe(true, 2)).expect(not(ready)).then(observe(true, 1)).expect(ready)
  run briefPanelTest = init.then(observe(true, 1)).then(observe(true, 2))
    .then(observe(false, 0)).then(observe(true, 0)).expect(credit == 0)
  run stalledTest = init.then(observe(true, 1)).then(observe(true, 2))
    .then(observe(true, 3)).expect(credit == 0)
}
