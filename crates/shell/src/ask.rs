//! Schedule the services’ own tools only while usage is visible or a warm-up needs a reading.
use crate::ai::{service, View};
use crate::app::{App, Tick};
use crate::jobs::Msg;
use crate::state::Page;
use crate::views::topic;
use os::util::now;
use smooth_core::config::{Island, Warm};
use smooth_core::usage::{Plan, Service, Trouble, YOUNG};
use smooth_platform as os;

impl App {
    /// Can anybody see the numbers?
    fn ai_view(&self) -> View {
        if self.widget(Island::Ai) || self.settings_page(Page::Ai) {
            View::Panel
        } else if self.shows(|i| i == Island::Ai) {
            View::Bar
        } else {
            View::Hidden
        }
    }
    /// Called with every repaint: begin when the numbers come into sight, and stop when nobody needs them.
    pub fn ai_demand(&mut self) {
        let waiting = self.waiting(Tick::Ai);
        let view = self.ai_view();
        let was = std::mem::replace(&mut self.st.ai.view, view);
        if view != View::Hidden {
            if was == View::Hidden || view == View::Panel && was != view {
                self.ai_look(YOUNG);
            } else if !waiting {
                self.after(Tick::Ai, 0);
            }
        } else if waiting && !self.st.cfg.ai.warm.values().any(|w| matches!(w, Warm::AfterReset | Warm::AtTimes)) {
            self.cancel(Tick::Ai);
        }
    }
    pub fn refresh_ai(&mut self) {
        self.ai_look(0);
        self.st.ai.refreshing = self.st.ai.readings.values().any(|r| r.busy);
        self.after(Tick::Limits, 0);
        self.dirty |= topic::LIMITS;
    }
    /// Somebody wants to look at them now.
    pub fn ai_look(&mut self, older_than: i64) {
        let t = now();
        for s in Service::ALL.iter().copied() {
            if self.st.cfg.ai.asks(s) && self.st.ai.readings.get(&s).is_none_or(|r| r.trouble != Some(Trouble::Spent) && (older_than == 0 || t < r.tried || t - r.tried > older_than)) {
                self.ai_read(s);
            }
        }
        self.after(Tick::Ai, 0);
    }
    /// Ask one service, on a thread of its own, unless that is being done.
    pub(crate) fn ai_read(&mut self, s: Service) {
        if !self.st.cfg.ai.asks(s) {
            return;
        }
        let r = self.st.ai.readings.entry(s).or_default();
        if std::mem::replace(&mut r.busy, true) {
            return;
        }
        self.dirty |= topic::LIMITS;
        let link = self.link.clone();
        if !os::util::try_thread("ai", move || link.send(Msg::Ai(s, os::ai::read(s)))) {
            self.link.send(Msg::Ai(s, Err(Trouble::Unreadable)));
        }
    }
    /// See to whatever is due, and find out when something is due next.
    pub fn ai_tick(&mut self) {
        let t = now();
        let mut next = t + 6 * 3600;
        if self.st.ai.view != View::Hidden {
            for &s in Service::ALL {
                if !self.st.cfg.ai.asks(s) {
                    continue;
                }
                let ai = &self.st.ai;
                let file = ai.files.iter().filter(|p| p.id == s.id()).map(|p| p.seen).max();
                let at = ai.readings.get(&s).map_or(Some(0), |r| r.automatic(t, file, ai.view == View::Panel));
                match at {
                    None => {}
                    Some(at) if at > t => next = next.min(at),
                    _ => self.ai_read(s),
                }
            }
        }
        next = next.min(self.warm_tick(t));
        self.later(Tick::Ai, (next - t).max(1) as u64 * 1000);
    }

    /// An answer has arrived.
    pub fn ai_answer(&mut self, s: Service, r: Result<Vec<Plan>, Trouble>) {
        if !self.st.cfg.ai.asks(s) {
            // Switched off in the meantime.
            self.st.ai.readings.remove(&s);
            return self.ai_gathered();
        }
        self.st.ai.readings.entry(s).or_default().take(r, now());
        self.ai_gathered();
        for account in self.st.ai.by_hand.iter().filter(|a| service(a) == Some(s)).cloned().collect::<Vec<_>>() {
            self.warm_by_hand(account);
        }
        self.after(Tick::Ai, 0);
    }
    fn ai_gathered(&mut self) {
        self.st.ai.gather();
        self.dirty |= topic::LIMITS;
        self.limits();
    }
    /// The settings are different now.
    pub fn ai_changed(&mut self) {
        self.st.ai.cancel_disabled(&self.st.cfg.ai);
        self.st.ai.readings.retain(|s, r| {
            if self.st.cfg.ai.asks(*s) {
                return true;
            }
            r.plans.clear();
            r.busy
        });
        self.st.ai.gather();
        self.st.ai.next.clear();
        self.later(Tick::Ai, 0);
    }
}
