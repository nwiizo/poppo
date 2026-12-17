use crate::timer::{Mode, State};
use std::f64::consts::TAU;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Chime {
    Once,
    Twice,
}

#[derive(Default)]
pub struct Chimes {
    history_len: Option<usize>,
    break_start: Option<i64>,
}

impl Chimes {
    // Observe the shared state so that CLI changes and tray clicks sound alike.
    pub fn update(&mut self, state: &State, expired: bool) -> Option<Chime> {
        let previous = self.history_len.replace(state.history.len());
        let finished = expired || previous.is_some_and(|len| state.history.len() > len);
        let rest = state.timer.as_ref().filter(|t| t.mode == Mode::Break);
        let new_break = (previous.is_some() || expired)
            && rest.is_some_and(|t| Some(t.started_ms) != self.break_start);
        self.break_start = rest.map(|t| t.started_ms);

        if new_break {
            return Some(if rest.is_some_and(|t| t.long_break) {
                Chime::Twice
            } else {
                Chime::Once
            });
        }
        if !finished {
            return None;
        }
        let last = state.history.last().filter(|e| e.completed)?;
        (last.mode == Mode::Break).then_some(Chime::Once)
    }
}

const RATE: u32 = 24_000;
const CALL_SAMPLES: u32 = RATE * 7 / 10;
const REPEAT_AT: u32 = RATE * 9 / 10;

pub fn wave_header(samples: u32) -> Vec<u8> {
    let mut wav = b"RIFF".to_vec();
    wav.extend((36 + samples * 2).to_le_bytes());
    wav.extend(b"WAVEfmt ");
    wav.extend(16_u32.to_le_bytes());
    wav.extend([1, 0, 1, 0]);
    wav.extend(RATE.to_le_bytes());
    wav.extend((RATE * 2).to_le_bytes());
    wav.extend([2, 0, 16, 0]);
    wav.extend(b"data");
    wav.extend((samples * 2).to_le_bytes());
    wav
}

// Two bellows pipes. A short higher call, a breath, then a longer falling note.
fn pipe(t: f64, hz: f64, duration: f64) -> f64 {
    if !(0.0..duration).contains(&t) {
        return 0.0;
    }
    let attack = 1.0 - (-t / 0.009).exp();
    let release = ((duration - t) / 0.105).min(1.0);
    let pressure = attack * release * release * (-t * 0.85).exp();
    let pitch = hz * (t - 0.016 * t * t - 0.00065 * (1.0 - (-t / 0.016).exp()));
    let phase = TAU * pitch + 0.075 * (TAU * 5.3 * t).sin();
    let flute = phase.sin() + 0.17 * (2.0 * phase + 0.4).sin() + 0.055 * (3.0 * phase).sin();
    let knock = (TAU * 257.0 * t).sin() * (-105.0 * t).exp();
    pressure * flute + 0.22 * knock
}

pub fn cuckoo_pcm(twice: bool) -> Vec<u8> {
    let samples = CALL_SAMPLES + if twice { REPEAT_AT } else { 0 };
    let mut wav = wave_header(samples);
    for i in 0..samples {
        let t = f64::from(i % REPEAT_AT) / f64::from(RATE);
        let call = pipe(t, 659.25, 0.195) + 0.94 * pipe(t - 0.245, 523.25, 0.445);
        wav.extend(((call * 16000.0) as i16).to_le_bytes());
    }
    wav
}

#[cfg(test)]
mod chime_tests {
    use super::*;
    use crate::timer::Action;

    #[test]
    fn each_completed_break_calls_once_and_starts_fresh_focus() {
        for long in [false, true] {
            let mut state = State::default();
            state.config.focus_minutes = 40;
            let mut chimes = Chimes::default();
            state
                .apply(
                    Action::Break {
                        long,
                        minutes: None,
                    },
                    1_000,
                )
                .unwrap();
            assert_eq!(poll(&mut chimes, &mut state, 1_001), None);
            state.apply(Action::Pause, 11_000).unwrap();
            assert_eq!(poll(&mut chimes, &mut state, 1_000_000), None);
            state.apply(Action::Resume, 1_001_000).unwrap();
            let end = 1_001_000 + if long { 890_000 } else { 290_000 };
            assert_eq!(poll(&mut chimes, &mut state, end - 1), None);
            assert_eq!(poll(&mut chimes, &mut state, end), Some(Chime::Once));
            let t = state.timer.as_ref().unwrap();
            assert_eq!(
                (t.mode, t.started_ms, t.clock(end)),
                (Mode::Focus, end, "40:00".into())
            );
            assert_eq!(poll(&mut chimes, &mut state, end + 500), None);
            assert_eq!(poll(&mut Chimes::default(), &mut state, end + 800), None);
            assert_eq!(state.history.len(), 1);
        }
    }

    #[test]
    fn stopping_a_break_keeps_the_timer_idle_and_quiet() {
        let mut state = State::default();
        let mut chimes = Chimes::default();
        state
            .apply(
                Action::Break {
                    long: true,
                    minutes: None,
                },
                1_000,
            )
            .unwrap();
        poll(&mut chimes, &mut state, 1_000);
        state.apply(Action::Stop { note: None }, 2_000).unwrap();
        assert_eq!(poll(&mut chimes, &mut state, 2_100), None);
        assert!(state.timer.is_none());
    }

    #[test]
    fn manual_completion_announces_a_break_but_stopping_does_not() {
        let mut state = State::default();
        state.config.stop_if_idle = true;
        let mut chimes = Chimes::default();
        state.apply(Action::Quick, 100).unwrap();
        assert_eq!(poll(&mut chimes, &mut state, 100), None);
        state.apply(Action::Stop { note: None }, 500).unwrap();
        assert_eq!(poll(&mut chimes, &mut state, 500), None);
        state.apply(Action::Quick, 600).unwrap();
        state.apply(Action::Complete, 1000).unwrap();
        assert_eq!(poll(&mut chimes, &mut state, 1000), Some(Chime::Once));
    }

    #[test]
    fn stop_if_idle_is_quiet_and_allows_a_fresh_rex_start() {
        let mut state = State::default();
        state.config.stop_if_idle = true;
        state.config.auto_start = true;
        state.config.focus_minutes = 1;
        let mut chimes = Chimes::default();
        state.apply(Action::Quick, 1_000).unwrap();
        assert_eq!(poll(&mut chimes, &mut state, 1_000), None);
        assert_eq!(poll(&mut chimes, &mut state, 500_000), None);
        assert!(state.timer.is_none());
        assert!(
            !state
                .start_for_agent("session:a", Some(60_000), 501_000)
                .unwrap()
        );
        assert!(
            state
                .start_for_agent("session:a", Some(502_000), 502_000)
                .unwrap()
        );
        assert_eq!(state.timer.as_ref().unwrap().mode, Mode::Focus);
    }

    #[test]
    fn long_chime_is_two_complete_calls_with_a_quiet_gap() {
        let one = cuckoo_pcm(false);
        let two = cuckoo_pcm(true);
        let call = &one[44..];
        let double = &two[44..];
        let repeat = REPEAT_AT as usize * 2;
        assert_eq!(call.len(), CALL_SAMPLES as usize * 2);
        assert!(call[..9000].iter().any(|s| *s != 0));
        assert!(call[9600..11500].iter().all(|s| *s == 0));
        assert!(call[12000..].iter().any(|s| *s != 0));
        assert_eq!(&double[..call.len()], call);
        assert!(double[call.len()..repeat].iter().all(|s| *s == 0));
        assert_eq!(&double[repeat..], call);
    }

    fn poll(chimes: &mut Chimes, state: &mut State, now: i64) -> Option<Chime> {
        let expired = state.expire(now).unwrap();
        chimes.update(state, expired)
    }

    #[test]
    fn short_then_long_cues_are_not_repeated_on_break_start_or_resume() {
        let mut state = State::default();
        state.config.long_break_every = 2;
        state.config.break_volume = 0;
        let mut chimes = Chimes::default();
        for (now, long, expected) in [(1000, false, Chime::Once), (1_500_000, true, Chime::Twice)] {
            state
                .apply(
                    Action::Start {
                        task: None,
                        minutes: Some(1),
                        flow: false,
                    },
                    now,
                )
                .unwrap();
            assert_eq!(poll(&mut chimes, &mut state, now), None);
            assert_eq!(poll(&mut chimes, &mut state, now + 60_000), Some(expected));
            assert_eq!(poll(&mut chimes, &mut state, now + 60_100), None);
            let rest = state.timer.as_ref().unwrap();
            assert_eq!(rest.mode, Mode::Break);
            assert_eq!(rest.long_break, long);
            assert_eq!(rest.started_ms, now + 60_000);
            assert_eq!(poll(&mut chimes, &mut state, now + 61_000), None);
            for at in [now + 65_000, now + 70_000] {
                state.apply(Action::Toggle, at).unwrap();
                assert_eq!(poll(&mut chimes, &mut state, at), None);
            }
            assert_eq!(
                poll(&mut chimes, &mut state, now + 1_200_000),
                Some(Chime::Once)
            );
            assert_eq!(state.timer.as_ref().unwrap().mode, Mode::Focus);
            state
                .apply(Action::Stop { note: None }, now + 1_200_100)
                .unwrap();
        }
    }

    #[test]
    fn direct_breaks_use_the_selected_duration_even_with_ticks_muted() {
        for (long, minutes, expected) in [
            (false, None, Chime::Once),
            (true, None, Chime::Twice),
            (false, Some(17), Chime::Twice),
        ] {
            let mut state = State::default();
            state.config.long_break_minutes = 17;
            state.config.break_volume = 0;
            let mut chimes = Chimes::default();
            assert_eq!(poll(&mut chimes, &mut state, 1), None);
            state.apply(Action::Break { long, minutes }, 100).unwrap();
            assert_eq!(poll(&mut chimes, &mut state, 100), Some(expected));
            assert_eq!(poll(&mut chimes, &mut state, 1100), None);
            assert_eq!(poll(&mut Chimes::default(), &mut state, 1100), None);
        }
    }
}
