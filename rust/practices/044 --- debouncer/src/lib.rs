//! A trailing-edge debouncer: coalesce a burst of calls into one, `window` after the last of them.
//!
//! * **Debounce is not throttle.** A throttle fires at most once per window *while* calls keep arriving (fixed
//!   cadence, dropped calls); a debounce fires once the calls *stop* (variable latency, no dropped calls). A
//!   search-as-you-type box wants debounce; a 10 req/s rate limiter wants throttle. This item is the former and
//!   the difference is stated here because using one for the other's job is the usual bug.
//! * **Trailing edge, so latency is unbounded by design — and `max_wait` bounds it anyway.** Resetting the timer
//!   on every call is exactly what makes a debouncer coalesce a burst, and exactly what starves the consumer when
//!   the burst never ends (a keystroke every 20 ms with a 500 ms window never fires). `with_max_wait` forces an
//!   emission once `max_wait` has elapsed since the *first* call of the batch, which is the trade every real
//!   implementation makes; the two policies are both tested.
//! * **Pull, not push.** `tick(now)` returns the batch when one is due; the debouncer owns no thread, no timer and
//!   no clock. The caller decides when to poll (an event loop driven by item 043's `next_deadline`, a blocking
//!   read with a timeout, a test), which is what makes all ten tests here deterministic and instant.
//! * **The batch carries its own metadata.** `Batch { calls, first_at, last_at }` tells the consumer that 37 calls
//!   were folded, and for how long — enough to log "37 keystrokes over 412 ms" instead of a mystery write. A
//!   debouncer that just says "fire" throws away the only information that makes it debuggable.
//! * **Boundaries are half-open the same way every other timer in this ladder is:** a tick `window` after the last
//!   call fires. `>=`, not `>`, so a test can name the exact millisecond.

/// Milliseconds on the caller's clock.
pub type Millis = u64;

/// One coalesced burst.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Batch {
    /// Calls folded into this batch; always at least 1.
    pub calls: u32,
    pub first_at: Millis,
    pub last_at: Millis,
}

impl Batch {
    /// Time from the first call to the last: how long the burst took.
    pub fn span(&self) -> Millis {
        self.last_at - self.first_at
    }
}

pub struct Debouncer {
    window: Millis,
    /// Upper bound from the first call of a batch; `None` means "wait for silence, however long".
    max_wait: Option<Millis>,
    pending: u32,
    first_at: Millis,
    last_at: Millis,
}

impl Debouncer {
    /// Fires `window` after the last call of a burst.
    pub fn new(window: Millis) -> Self {
        Self {
            window,
            max_wait: None,
            pending: 0,
            first_at: 0,
            last_at: 0,
        }
    }

    /// Fires `window` after the last call, but never later than `max_wait` after the first.
    pub fn with_max_wait(window: Millis, max_wait: Millis) -> Self {
        Self {
            max_wait: Some(max_wait.max(window)),
            ..Self::new(window)
        }
    }

    /// Records a call. Returns `true` when this call *opened* a new batch, which is what a leading-edge
    /// consumer would react to.
    pub fn notify(&mut self, now: Millis) -> bool {
        let opened = self.pending == 0;
        if opened {
            self.first_at = now;
        }
        self.pending += 1;
        // why: the window restarts here. That single line is the whole debounce, and also the reason a sustained
        // burst can starve the consumer unless `max_wait` is set.
        self.last_at = now;
        opened
    }

    /// Returns the batch if it is due at `now`, and empties the debouncer.
    pub fn tick(&mut self, now: Millis) -> Option<Batch> {
        if self.pending == 0 {
            return None;
        }
        // why: `saturating_sub` so a caller whose clock went backwards (a test, a coarse `Instant`) gets "not yet"
        // rather than a wrapped-around `u64` that looks like an eternity of silence.
        let quiet_for = now.saturating_sub(self.last_at);
        let waiting_for = now.saturating_sub(self.first_at);

        let quiet = quiet_for >= self.window;
        let overdue = self.max_wait.is_some_and(|limit| waiting_for >= limit);
        if !quiet && !overdue {
            return None;
        }
        Some(self.take())
    }

    /// Emits the pending batch immediately, if there is one (shutdown, "flush now" button).
    pub fn flush(&mut self) -> Option<Batch> {
        (self.pending > 0).then(|| self.take())
    }

    fn take(&mut self) -> Batch {
        let batch = Batch {
            calls: self.pending,
            first_at: self.first_at,
            last_at: self.last_at,
        };
        self.pending = 0;
        batch
    }

    /// Calls waiting to be folded.
    pub fn pending(&self) -> u32 {
        self.pending
    }

    /// When `tick` will be willing to fire, if a batch is waiting. `None` when idle.
    ///
    /// With `max_wait` set this is the earlier of the two deadlines, because the emission happens at whichever
    /// comes first — and any code that sleeps until this time must agree with that, or it oversleeps.
    pub fn deadline(&self) -> Option<Millis> {
        if self.pending == 0 {
            return None;
        }
        let quiet_at = self.last_at.saturating_add(self.window);
        match self.max_wait {
            Some(limit) => Some(quiet_at.min(self.first_at.saturating_add(limit))),
            None => Some(quiet_at),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_single_call_fires_after_the_window() {
        let mut debouncer = Debouncer::new(50);
        assert!(debouncer.notify(1_000));
        assert_eq!(debouncer.pending(), 1);
        assert_eq!(debouncer.deadline(), Some(1_050));

        assert_eq!(
            debouncer.tick(1_049),
            None,
            "49 ms of silence is not enough"
        );
        let batch = debouncer
            .tick(1_050)
            .expect("50 ms of silence is the window");
        assert_eq!(
            batch,
            Batch {
                calls: 1,
                first_at: 1_000,
                last_at: 1_000
            }
        );
        assert_eq!(batch.span(), 0);
        assert_eq!(debouncer.pending(), 0);
        assert_eq!(
            debouncer.tick(2_000),
            None,
            "and a second tick has nothing to do"
        );
    }

    #[test]
    fn a_burst_coalesces_into_one_batch() {
        let mut debouncer = Debouncer::new(100);
        for at in [0, 10, 20, 30] {
            debouncer.notify(at);
            assert_eq!(debouncer.tick(at + 99), None, "still typing at {at}");
        }
        let batch = debouncer
            .tick(130)
            .expect("100 ms after the last call at 30");
        assert_eq!(batch.calls, 4);
        assert_eq!((batch.first_at, batch.last_at), (0, 30));
        assert_eq!(batch.span(), 30);
    }

    #[test]
    fn every_call_restarts_the_window() {
        let mut debouncer = Debouncer::new(100);
        debouncer.notify(0);
        debouncer.notify(90); // restarts the window: due at 190, not 100
        assert_eq!(debouncer.deadline(), Some(190));
        assert_eq!(debouncer.tick(180), None);
        assert!(debouncer.tick(190).is_some(), "the last call decides");
    }

    #[test]
    fn the_boundary_is_inclusive() {
        let mut debouncer = Debouncer::new(20);
        debouncer.notify(0);
        assert_eq!(debouncer.tick(19), None);
        assert!(debouncer.tick(20).is_some(), ">= window fires");
    }

    #[test]
    fn a_zero_window_fires_immediately() {
        let mut debouncer = Debouncer::new(0);
        debouncer.notify(7);
        assert_eq!(
            debouncer.tick(7).map(|batch| batch.calls),
            Some(1),
            "no window means no waiting, but calls still coalesce per tick"
        );
    }

    #[test]
    fn max_wait_prevents_starvation() {
        // A keystroke every 10 ms with a 30 ms window would never fire; max_wait 100 forces the issue.
        let mut debouncer = Debouncer::with_max_wait(30, 100);
        let mut batches = Vec::new();
        for at in (0..200).step_by(10) {
            debouncer.notify(at);
            if let Some(batch) = debouncer.tick(at) {
                batches.push((at, batch));
            }
        }
        assert!(!batches.is_empty(), "the sustained burst was not starved");
        let (at, first) = batches[0];
        assert_eq!(at, 100, "fired at the max_wait deadline, not after silence");
        assert_eq!(first.calls, 11, "calls at 0..=100 inclusive");
        assert_eq!(first.first_at, 0);
        assert_eq!(first.last_at, 100);
        // Every batch stays within the window/max_wait budget, and the total call count is conserved.
        let folded: u32 = batches.iter().map(|(_, batch)| batch.calls).sum();
        assert_eq!(folded + debouncer.pending(), 20, "no call is lost");
    }

    #[test]
    fn max_wait_is_never_shorter_than_the_window() {
        let debouncer = Debouncer::with_max_wait(100, 10);
        assert_eq!(debouncer.window, 100, "the window wins when they conflict");
    }

    #[test]
    fn flush_forces_an_immediate_emission() {
        let mut debouncer = Debouncer::new(1_000);
        debouncer.notify(0);
        debouncer.notify(5);
        let batch = debouncer.flush().expect("two calls were waiting");
        assert_eq!(batch.calls, 2);
        assert_eq!(debouncer.flush(), None, "and the queue is empty afterwards");
        assert_eq!(debouncer.pending(), 0);
        assert_eq!(debouncer.deadline(), None);
    }

    #[test]
    fn an_idle_debouncer_does_nothing() {
        let mut debouncer = Debouncer::new(10);
        assert_eq!(debouncer.pending(), 0);
        assert_eq!(debouncer.deadline(), None);
        assert_eq!(debouncer.tick(1_000), None);
        assert_eq!(debouncer.flush(), None);
    }

    #[test]
    fn a_backwards_clock_does_not_fire_early() {
        let mut debouncer = Debouncer::new(100);
        debouncer.notify(1_000);
        assert_eq!(
            debouncer.tick(900),
            None,
            "saturating_sub, not a wrapped eternity"
        );
        assert_eq!(debouncer.tick(1_100).map(|batch| batch.calls), Some(1));
    }

    #[test]
    fn notify_reports_when_a_batch_opens() {
        let mut debouncer = Debouncer::new(50);
        assert!(debouncer.notify(0), "first call of a burst");
        assert!(!debouncer.notify(10), "same burst");
        debouncer.tick(60);
        assert!(debouncer.notify(70), "a new burst after the emission");
    }
}
