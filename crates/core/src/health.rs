//! Whether a start went well. A bar in place of the taskbar must never be what keeps somebody out of their computer.
use std::time::Duration;

/// This long without an answer is no longer a slow computer.
const STUCK: Duration = Duration::from_secs(20);
/// Once it has run for this long, the start went well.
const WELL: Duration = Duration::from_secs(60);
/// One look takes no longer than this. Anything beyond is time the computer spent asleep.
const LOOK: Duration = Duration::from_secs(5);

/// What is written down from the beginning of a start until it is known to have gone well.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Note {
    /// It was closed because of trouble, and waits for somebody to open it. Otherwise a start never came to its end.
    pub held: bool,
    /// It started with Windows before that, and does again once a start has gone well.
    pub autostart: bool,
}
impl Note {
    pub fn parse(s: &str) -> Note {
        let has = |w| s.split_whitespace().any(|x| x == w);
        Note { held: has("held"), autostart: has("autostart") }
    }
    pub fn text(self) -> &'static str {
        match (self.held, self.autostart) {
            (false, false) => "starting",
            (false, true) => "starting autostart",
            (true, false) => "held",
            (true, true) => "held autostart",
        }
    }
    /// What is left of it when the program was closed properly before its start was known to have gone well.
    pub fn closed(self) -> Option<Note> {
        self.autostart.then_some(Note { held: true, ..self })
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Verdict {
    Wait,
    Well,
    Stuck,
}
/// Watches over the first minute.
#[derive(Default)]
pub struct Watch {
    all: Duration,
    /// How long the bar and Explorer have not answered.
    silent: [Duration; 2],
}
impl Watch {
    /// After every look: who answered, and the time since the last one.
    pub fn look(&mut self, bar: bool, explorer: bool, since: Duration) -> Verdict {
        let since = since.min(LOOK);
        self.all += since;
        for (silent, answers) in self.silent.iter_mut().zip([bar, explorer]) {
            *silent = if answers { Duration::ZERO } else { *silent + since };
        }
        match self.silent.iter().max() {
            Some(s) if *s >= STUCK => Verdict::Stuck,
            Some(s) if s.is_zero() && self.all >= WELL => Verdict::Well,
            _ => Verdict::Wait,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const SEC: Duration = Duration::from_secs(1);

    #[test]
    fn notes_come_back_as_they_were_written() {
        for held in [false, true] {
            for autostart in [false, true] {
                let n = Note { held, autostart };
                assert_eq!(Note::parse(n.text()), n);
            }
        }
        assert_eq!(Note::parse(""), Note::default(), "a start all the same");
    }
    #[test]
    fn a_proper_end_only_keeps_what_is_owed() {
        assert_eq!(Note::default().closed(), None);
        let n = Note { held: false, autostart: true };
        assert_eq!(n.closed(), Some(Note { held: true, autostart: true }));
    }
    #[test]
    fn a_good_minute_is_enough() {
        let mut w = Watch::default();
        assert!((1..60).all(|_| w.look(true, true, SEC) == Verdict::Wait));
        assert_eq!(w.look(true, true, SEC), Verdict::Well);
    }
    #[test]
    fn whoever_stays_silent_is_stuck() {
        for (bar, explorer) in [(false, true), (true, false), (false, false)] {
            let mut w = Watch::default();
            assert!((1..20).all(|_| w.look(bar, explorer, SEC) == Verdict::Wait));
            assert_eq!(w.look(bar, explorer, SEC), Verdict::Stuck);
        }
    }
    #[test]
    fn slow_is_not_stuck() {
        let mut w = Watch::default();
        // Nineteen seconds of loading, one answer, and again.
        for _ in 0..3 {
            assert!((0..19).all(|_| w.look(false, true, SEC) == Verdict::Wait));
            assert_ne!(w.look(true, true, SEC), Verdict::Stuck);
        }
        // Silent at the end of the minute: nobody knows yet.
        let mut w = Watch::default();
        assert!((0..59).all(|_| w.look(true, true, SEC) == Verdict::Wait));
        assert_eq!(w.look(true, false, SEC), Verdict::Wait);
        assert_eq!(w.look(true, true, SEC), Verdict::Well);
        // One after the other is not the same as one for long.
        let mut w = Watch::default();
        assert!((0..15).all(|_| w.look(false, true, SEC) == Verdict::Wait));
        assert!((0..15).all(|_| w.look(true, false, SEC) == Verdict::Wait));
    }
    #[test]
    fn sleep_does_not_count() {
        let mut w = Watch::default();
        assert_eq!(w.look(false, false, SEC * 3600), Verdict::Wait);
        assert_eq!(w.look(true, true, SEC * 3600), Verdict::Wait);
    }
}
