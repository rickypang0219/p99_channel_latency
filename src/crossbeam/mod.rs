use crossbeam::channel::{bounded, TrySendError};
use std::thread;
use std::time::Instant;

use super::thread_pinning::pin_thread;

#[repr(align(128))]
struct Message {
    sent_at: Instant,
}

pub(crate) fn run_benchmark() {
    println!("--- Running Crossbeam Benchmark (Decoupled Metrics Mode) ---");
    let (tx, rx) = bounded::<Message>(128);
    let (metric_tx, metric_rx) = bounded::<f64>(10240);

    // 1. Spawn Dedicated Metrics Thread
    thread::spawn(move || {
        for duration_secs in metric_rx {
            crate::metrics::LATENCY_HISTOGRAM.observe(duration_secs);
        }
    });

    // 2. Spawn Producer
    let producer = thread::spawn(move || {
        pin_thread(0); // Linux: Core 0. macOS: QoS Interactive.
        loop {
            tx.send(Message {
                sent_at: Instant::now(),
            })
            .unwrap();
        }
    });

    // 3. Consumer Thread
    pin_thread(1); // Linux: Core 1. macOS: QoS Interactive.

    let mut counter: u64 = 0;
    loop {
        match rx.try_recv() {
            Ok(msg) => {
                counter += 1;
                if counter % 100 == 0 {
                    let duration = msg.sent_at.elapsed().as_secs_f64();
                    match metric_tx.try_send(duration) {
                        Ok(_) => {}
                        Err(TrySendError::Full(_)) => {}
                        Err(TrySendError::Disconnected(_)) => break,
                    }
                }
            }
            Err(crossbeam::channel::TryRecvError::Empty) => {
                std::hint::spin_loop();
            }
            Err(crossbeam::channel::TryRecvError::Disconnected) => break,
        }
    }

    producer.join().unwrap();
}
