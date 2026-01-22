use crossbeam::channel::{bounded, TrySendError};
use std::thread;
use std::time::Instant;

#[repr(align(128))]
struct Message {
    sent_at: Instant,
}

#[cfg(target_os = "macos")]
fn set_mac_os_qos() {
    // QOS_CLASS_USER_INTERACTIVE = 0x21
    // This tells macOS scheduling that this thread is latency-critical (User UI related).
    // It heavily discourages the OS from moving this thread to an Efficiency Core (E-Core).
    unsafe {
        // Safe cast using transmute because qos_class_t is ABI-compatible with u32 (C enum)
        let qos_class: libc::qos_class_t = std::mem::transmute(0x21u32);
        libc::pthread_set_qos_class_self_np(qos_class, 0);
    }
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
        set_mac_os_qos(); // PIN to Performance Core
        loop {
            tx.send(Message {
                sent_at: Instant::now(),
            })
            .unwrap();
        }
    });

    // 3. Consumer Thread
    set_mac_os_qos(); // PIN to Performance Core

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
