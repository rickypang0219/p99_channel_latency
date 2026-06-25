/* The Raw disruptor support SPSC and Busy spinning strategy */
mod barrier;
mod builder;
mod consumer;
mod cursor;
mod producer;
mod ringbuffer;
mod types;
mod wait_strategies;

use super::thread_pinning::pin_thread;

pub(crate) fn test() {
    pin_thread(0);
    println!("Hello world")
}
