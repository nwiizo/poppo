/// @check
module rex_start {
  // One tracked record. 0 idle, 1 focus, 2 paused focus, 3 break.
  // A report can be older than, equal to, or newer than the last stop.
  var phase: int
  var working: bool
  var previous: int
  var wasWorking: bool
  var op: int
  var started: bool

  action init = all {
    phase' = 0, working' = false, previous' = 0,
    wasWorking' = false, op' = 0, started' = false,
  }

  // 1 start, 2 pause, 3 resume, 4 stop, 5 complete, 6 done,
  // 7 older Working, 8 equal Working, 9 fresh Working.
  action applyEvent(event: int): bool = {
    val accept = phase == 0 and not(working) and event == 9
    all {
      op' = event, previous' = phase, wasWorking' = working,
      working' = if (event >= 6) event != 6 else working,
      started' = accept,
      phase' = if (event == 4) 0
        else if (accept or (event == 1 and phase == 0)) 1
        else if (event == 2 and phase == 1) 2
        else if (event == 3 and phase == 2) 1
        else if (event == 5 and (phase == 1 or phase == 2)) 3
        else phase,
    }
  }
  action step = {
    nondet event = 1.to(9).oneOf()
    applyEvent(event)
  }

  /// @check
  val protectedTimer = (op < 6 or previous == 0) or (phase == previous and not(started))
  /// @check
  val noReplay = (op < 6 or (op == 9 and not(wasWorking))) or (not(started) and phase == previous)
  /// @check
  val newTurn = not(op == 9 and previous == 0 and not(wasWorking)) or (started and phase == 1)

  run delayedTest = init.then(applyEvent(1)).then(applyEvent(4)).then(applyEvent(7))
    .expect(phase == 0).then(applyEvent(6)).then(applyEvent(8)).expect(phase == 0)
  run progressTest = init.then(applyEvent(9)).then(applyEvent(4)).then(applyEvent(9))
    .expect(phase == 0).then(applyEvent(6)).then(applyEvent(9)).expect(started)
  run pausedTest = init.then(applyEvent(1)).then(applyEvent(2)).then(applyEvent(9))
    .expect(phase == 2).then(applyEvent(3)).expect(phase == 1)
  run breakTest = init.then(applyEvent(1)).then(applyEvent(5)).then(applyEvent(9))
    .expect(phase == 3).then(applyEvent(4)).then(applyEvent(9)).expect(phase == 0)
}
