use crossbeam::utils::CachePadded;
use std::sync::{
    atomic::{fence, AtomicI64, Ordering},
    Arc,
};
use thiserror::Error;

use crate::raw_disruptor::barrier::Barrier;
use crate::raw_disruptor::cursor::Cursor;
use crate::raw_disruptor::ringbuffer::RingBuffer;
use crate::raw_disruptor::types::Sequence;

pub struct EventPoller<E, B> {
    ring_buffer: Arc<RingBuffer<E>>,
    dependent_barrier: Arc<B>,
    shutdown_at_sequence: Arc<CachePadded<AtomicI64>>,
    cursor: Arc<Cursor>,
}

#[derive(Debug, PartialEq, Error)]
pub enum Polling {
    /// Indicates that there are no events available to process.
    #[error("No available events.")]
    NoEvents,
    /// Indicates that the Disruptor has been shut down.
    #[error("Disruptor is shut down.")]
    Shutdown,
}

pub struct EventGuard<'p, E, B> {
    parent: &'p mut EventPoller<E, B>,
    sequence: Sequence,
    available: Sequence,
}
