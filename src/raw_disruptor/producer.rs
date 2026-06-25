use std::sync::{
    atomic::{fence, AtomicI64, Ordering},
    Arc,
};

use crossbeam::utils::CachePadded;
use thiserror::Error;

use crate::raw_disruptor::barrier::{Barrier, NONE};
use crate::raw_disruptor::consumer::Consumer;
use crate::raw_disruptor::cursor::Cursor;
use crate::raw_disruptor::ringbuffer::RingBuffer;
use crate::raw_disruptor::types::Sequence;

pub trait ProducerBarrier {
    fn publish(&self, sequence: Sequence);
}

#[derive(Debug, Error, PartialEq)]
#[error("RingBuffer is full")]
pub struct RingBufferFull;

#[derive(Debug, Error, PartialEq)]
#[error("Missing free slots in Ring Buffer: {0}")]
pub struct MissingFreeSlots(pub u64);

pub trait Producer<E> {
    fn try_publish<F>(&mut self, update: F) -> Result<Sequence, RingBufferFull>
    where
        F: FnOnce(&mut E);

    fn publish<F>(&mut self, update: F)
    where
        F: FnOnce(&mut E);
}

pub struct SingleProducer<E, C> {
    shutdown_at_sequence: Arc<CachePadded<AtomicI64>>,
    ring_buffer: Arc<RingBuffer<E>>,
    producer_barrier: Arc<SingleProducerBarrier>,
    consumers: Vec<Consumer>,
    consumer_barrier: C,
    sequence: Sequence,
    sequence_clear_of_consumers: Sequence,
}

impl<E, C> SingleProducer<E, C>
where
    C: Barrier,
{
    pub fn new(
        shutdown_at_sequence: Arc<CachePadded<AtomicI64>>,
        ring_buffer: Arc<RingBuffer<E>>,
        producer_barrier: Arc<SingleProducerBarrier>,
        consumers: Vec<Consumer>,
        consumer_barrier: C,
    ) -> Self {
        let sequence_clear_of_consumers = ring_buffer.size() - 1;
        SingleProducer {
            shutdown_at_sequence,
            ring_buffer,
            producer_barrier,
            consumers,
            consumer_barrier,
            sequence: 0,
            sequence_clear_of_consumers,
        }
    }

    #[inline]
    fn next_sequences(&mut self, n: usize) -> Result<Sequence, MissingFreeSlots> {
        let n = n as i64;
        let n_next = self.sequence - 1 + n;

        if self.sequence_clear_of_consumers < n_next {
            let last_publish = self.sequence - 1;
            let rear_sequence_read = self.consumer_barrier.get_after(last_publish);
            let free_slots = self
                .ring_buffer
                .free_slots(last_publish, rear_sequence_read);
            if free_slots < n {
                return Err(MissingFreeSlots((n - free_slots) as u64));
            }
            fence(Ordering::Acquire);
            self.sequence_clear_of_consumers = last_publish + free_slots;
        }
        Ok(n_next)
    }

    fn apply_update<F>(&mut self, update: F) -> Sequence
    where
        F: FnOnce(&mut E),
    {
        let sequence = self.sequence;
        let event_ptr = self.ring_buffer.get(sequence);
        let event = unsafe { &mut *event_ptr };
        update(event);
        self.producer_barrier.publish(sequence);
        self.sequence += 1;
        sequence
    }
}

impl<E, C> Producer<E> for SingleProducer<E, C>
where
    C: Barrier,
{
    #[inline]
    fn try_publish<F>(&mut self, update: F) -> Result<Sequence, RingBufferFull>
    where
        F: FnOnce(&mut E),
    {
        self.next_sequences(1).map_err(|_| RingBufferFull)?;
        let sequence = self.apply_update(update);
        Ok(sequence)
    }

    #[inline]
    fn publish<F>(&mut self, update: F)
    where
        F: FnOnce(&mut E),
    {
        while self.next_sequences(1).is_err() { /* Empty. */ }
        self.apply_update(update);
    }
}

impl<E, C> Drop for SingleProducer<E, C> {
    fn drop(&mut self) {
        self.shutdown_at_sequence
            .store(self.sequence, Ordering::Relaxed);
        self.consumers.iter_mut().for_each(|c| c.join());
    }
}

struct SingleProducerBarrier {
    cursor: Cursor,
}

impl SingleProducerBarrier {
    pub fn new() -> Self {
        SingleProducerBarrier {
            cursor: Cursor::new(NONE),
        }
    }
}

impl Barrier for SingleProducerBarrier {
    #[inline]
    fn get_after(&self, _prev: Sequence) -> Sequence {
        self.cursor.relaxed_value()
    }
}

// ProducerBarrier should handle Release Store for memoryBarrier
impl ProducerBarrier for SingleProducerBarrier {
    #[inline]
    fn publish(&self, sequence: Sequence) {
        self.cursor.store(sequence);
    }
}
