//! A motion that depends on its own past, answered for any moment: the state is kept once a second and replayed from there.

/// Length of one step.
const STEP_MS: f64 = 8.0;
/// Steps between two kept states: one second.
const STEPS_PER_STATE: usize = 125;

/// The states of a motion between two moments.
pub(crate) struct Replay<S> {
    start: f64,
    /// The state at the start and after each full second.
    states: Vec<S>,
}

impl<S: Clone> Replay<S> {
    /// Follows the motion from `first` at `start` to `end`. `step(state, time, length)` moves the state on so that it is the one at
    /// `time`.
    pub(crate) fn new(start: f64, end: f64, first: S, step: impl Fn(&mut S, f64, f64)) -> Self {
        let mut state = first;
        let mut states = vec![state.clone()];
        let count = ((end - start).max(0.0) / STEP_MS) as usize;
        // Every step, but only one state a second
        for number in 1..=count {
            step(&mut state, start + number as f64 * STEP_MS, STEP_MS);
            // A full second
            if number % STEPS_PER_STATE == 0 {
                states.push(state.clone());
            }
        }
        Self { start, states }
    }

    /// The state at `time`; the last kept one goes on after the end. `None` never happens, there is always a first state.
    pub(crate) fn at(&self, time: f64, step: impl Fn(&mut S, f64, f64)) -> Option<S> {
        let passed = (time - self.start).max(0.0);
        let whole = (passed / STEP_MS) as usize;
        let kept = (whole / STEPS_PER_STATE).min(self.states.len().saturating_sub(1));
        let mut state = self.states.get(kept)?.clone();
        // The steps since the kept state
        for number in kept * STEPS_PER_STATE + 1..=whole {
            step(&mut state, self.start + number as f64 * STEP_MS, STEP_MS);
        }
        let rest = passed - whole as f64 * STEP_MS;
        // The part of a step up to the moment
        if rest > 0.0 {
            step(&mut state, self.start + passed, rest);
        }
        Some(state)
    }
}

/// The effect of a step that is computed once for the usual length.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Stepper {
    config: crate::SpringConfig,
    usual: crate::spring::Step,
}

impl Stepper {
    /// Steps of the spring `config`.
    pub(crate) fn new(config: crate::SpringConfig) -> Self {
        Self {
            config,
            usual: config.step(STEP_MS),
        }
    }

    /// The effect of `ms`.
    pub(crate) fn step(&self, ms: f64) -> crate::spring::Step {
        // Only the last part of a step has another length
        if ms == STEP_MS {
            self.usual
        } else {
            self.config.step(ms)
        }
    }
}
