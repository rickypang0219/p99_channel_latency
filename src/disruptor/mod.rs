use disruptor::*;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::Instant;

use super::thread_pinning::pin_thread;

#[repr(align(128))]
struct Event {
    sent_at: Instant,
}

impl Default for Event {
    fn default() -> Self {
        Self {
            sent_at: Instant::now(),
        }
    }
}

pub fn run_benchmark() {
    println!("--- Running Disruptor Benchmark (Continuous Mode | 1/100 Direct Sampling) ---");

    let factory = || Event::default();

    // Pinning flag for the consumer (handled inside the event callback)
    let consumer_pinned = Arc::new(AtomicBool::new(false));
    let consumer_pinned_clone = consumer_pinned.clone();

    // Local counter for sampling (moved into the closure)
    let mut counter: u64 = 0;

    let mut producer = build_single_producer(4096, factory, BusySpin)
        .handle_events_with(move |event: &Event, _, _| {
            // Pin the consumer thread once
            if !consumer_pinned_clone.load(Ordering::Relaxed) {
                pin_thread(1); // Pin consumer to Core 1 (or interactive QoS on macOS)
                consumer_pinned_clone.store(true, Ordering::Relaxed);
            }

            counter += 1;
            if counter % 100 == 0 {
                let duration = event.sent_at.elapsed();
                crate::metrics::LATENCY_HISTOGRAM.observe(duration.as_secs_f64());
            }
        })
        .build();

    let producer_thread = thread::spawn(move || {
        pin_thread(0); // Pin producer to Core 0 (or interactive QoS on macOS)
        loop {
            producer.publish(|e| {
                e.sent_at = Instant::now();
            });
        }
    });

    producer_thread.join().unwrap();
}
