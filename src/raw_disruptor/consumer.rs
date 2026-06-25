use std::sync::{
    atomic::{fence, AtomicI64, Ordering},
    Arc,
};
use std::thread::JoinHandle;

use crate::raw_disruptor::barrier::Barrier;
use crate::raw_disruptor::cursor::Cursor;
use crate::raw_disruptor::types::Sequence;
use crate::raw_disruptor::wait_strategies::WaitStrategy;
use crossbeam::utils::CachePadded;

pub struct Consumer {
    join_handle: Option<JoinHandle<()>>,
}

impl Consumer {
    pub fn new(join_handle: JoinHandle<()>) -> Self {
        Consumer {
            join_handle: Some(join_handle),
        }
    }

    pub fn join(&mut self) {
        if let Some(h) = self.join_handle.take() {
            h.join().expect("Consumer should not panic!")
        }
    }
}

pub struct SingleConsumerBarrier {
    cursor: Arc<Cursor>,
}

impl SingleConsumerBarrier {
    pub fn new(cursor: Arc<Cursor>) -> SingleConsumerBarrier {
        SingleConsumerBarrier { cursor }
    }
}

impl Barrier for SingleConsumerBarrier {
    #[inline]
    fn get_after(&self, _lower_bound: Sequence) -> Sequence {
        self.cursor.relaxed_value()
    }
}
