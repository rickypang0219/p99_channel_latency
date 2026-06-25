use super::types::Sequence;
use std::hint;

pub trait WaitStrategy: Copy + Send {
    fn wait_for(&self, sequence: Sequence);
}

// Lowest Latency Possilble
#[derive(Copy, Clone)]
pub struct BusySpin;

impl WaitStrategy for BusySpin {
    #[inline]
    fn wait_for(&self, _sequence: Sequence) {
        // do nothing just spin
    }
}

#[derive(Clone, Copy)]
pub struct BusySpinWithSpinLoopHint;

impl WaitStrategy for BusySpinWithSpinLoopHint {
    #[inline]
    fn wait_for(&self, _sequence: Sequence) {
        hint::spin_loop();
    }
}
