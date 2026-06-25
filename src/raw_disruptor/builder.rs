use crossbeam::utils::CachePadded;
use std::sync::{atomic::AtomicI64, Arc};

use crate::raw_disruptor::barrier::{Barrier, NONE};
use crate::raw_disruptor::consumer::Consumer;
use crate::raw_disruptor::cursor::Cursor;
use crate::raw_disruptor::producer::SingleProducer;
use crate::raw_disruptor::ringbuffer::RingBuffer;
use crate::raw_disruptor::types::Sequence;
use crate::raw_disruptor::wait_strategies::WaitStrategy;

// no consumer
pub struct NC;

// single consumer
pub struct SC;
