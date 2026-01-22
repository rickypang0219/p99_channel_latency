use disruptor::*;
use std::thread;
use std::time::Instant;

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
    println!("--- Running Disruptor Benchmark (Continuous Mode) ---");

    let factory = || Event::default();

    let mut producer = build_single_producer(4096, factory, BusySpin)
        .handle_events_with(move |event: &Event, _, _| {
            let duration = event.sent_at.elapsed();
            crate::metrics::LATENCY_HISTOGRAM.observe(duration.as_secs_f64());
        })
        .build();

    let producer_thread = thread::spawn(move || loop {
        producer.publish(|e| {
            e.sent_at = Instant::now();
        });
    });

    producer_thread.join().unwrap();
}
