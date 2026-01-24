use crossbeam::channel::{bounded, TrySendError};
use std::thread;
use std::time::Instant;

#[repr(align(128))]
struct Message {
    sent_at: Instant,
}

#[cfg(target_os = "macos")]
fn pin_thread(_core_id: usize) {
    // macOS: Use QoS "Soft Pinning" to P-Cores
    unsafe {
        libc::pthread_set_qos_class_self_np(libc::qos_class_t::QOS_CLASS_USER_INTERACTIVE, 0);
    }
}

#[cfg(target_os = "linux")]
fn pin_thread(core_id: usize) {
    // Attempt to find P-cores on Intel Hybrid architecture
    let p_cores = get_p_cores();
    if !p_cores.is_empty() {
        if let Some(&physical_core_id) = p_cores.get(core_id) {
            let core = core_affinity::CoreId {
                id: physical_core_id,
            };
            core_affinity::set_for_current(core);
            println!("Pinned thread {} to P-Core {}", core_id, physical_core_id);
            return;
        }
    }

    // Fallback: Use Strict Pinning via core_affinity to any core
    let core_ids = core_affinity::get_core_ids().unwrap();
    if let Some(core) = core_ids.get(core_id) {
        core_affinity::set_for_current(*core);
        println!("Pinned thread {} to Core {}", core_id, core.id);
    }
}

#[cfg(all(not(target_os = "macos"), not(target_os = "linux")))]
fn pin_thread(core_id: usize) {
    // Windows/Other: Use Strict Pinning via core_affinity
    let core_ids = core_affinity::get_core_ids().unwrap();
    if let Some(core) = core_ids.get(core_id) {
        core_affinity::set_for_current(*core);
    }
}

#[cfg(target_os = "linux")]
fn get_p_cores() -> Vec<usize> {
    use std::fs;
    use std::path::Path;

    // This path exists on Intel Hybrid CPUs with proper kernel support
    let path = "/sys/devices/cpu_core/cpus";

    if !Path::new(path).exists() {
        return Vec::new();
    }

    let content = fs::read_to_string(path).unwrap_or_default();
    parse_cpu_list(&content.trim())
}

#[cfg(target_os = "linux")]
fn parse_cpu_list(list: &str) -> Vec<usize> {
    let mut cpus = Vec::new();
    for part in list.split(',') {
        if let Some((start, end)) = part.split_once('-') {
            let start: usize = start.parse().unwrap_or(0);
            let end: usize = end.parse().unwrap_or(0);
            for i in start..=end {
                cpus.push(i);
            }
        } else if let Ok(cpu) = part.parse::<usize>() {
            cpus.push(cpu);
        }
    }
    cpus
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
