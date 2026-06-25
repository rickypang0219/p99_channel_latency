use crossbeam::utils::CachePadded;
use std::sync::atomic::{AtomicI64, Ordering};

use super::types::Sequence;

pub struct Cursor {
    counter: CachePadded<AtomicI64>,
}

impl Cursor {
    pub fn new(start_value: i64) -> Self {
        Cursor {
            counter: CachePadded::new(AtomicI64::new(start_value)),
        }
    }

    #[inline]
    pub fn compare_exchange(&self, current: Sequence, next: Sequence) -> Result<i64, i64> {
        self.counter
            .compare_exchange(current, next, Ordering::AcqRel, Ordering::Relaxed)
    }

    #[inline]
    pub fn store(&self, sequence: Sequence) {
        self.counter.store(sequence, Ordering::Release);
    }

    #[inline]
    pub fn load(&self) -> i64 {
        self.counter.load(Ordering::Acquire)
    }

    #[inline]
    pub fn relaxed_value(&self) -> Sequence {
        self.counter.load(Ordering::Relaxed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cursor_operation() {
        let cursor: Cursor = Cursor::new(0);

        assert_eq!(cursor.compare_exchange(0, 1).ok().unwrap(), 0);
        assert_eq!(cursor.compare_exchange(1, 0).ok().unwrap(), 1);

        // simulate other thread updating the cursor
        assert_eq!(cursor.compare_exchange(1, 0).err().unwrap(), 0);
        cursor.store(100);
        assert_eq!(cursor.load(), 100);
    }
}
