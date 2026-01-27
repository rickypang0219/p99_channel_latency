#[cfg(target_os = "macos")]
pub(crate) fn pin_thread(_core_id: usize) {
    // macOS: Use QoS "Soft Pinning" to P-Cores
    unsafe {
        libc::pthread_set_qos_class_self_np(libc::qos_class_t::QOS_CLASS_USER_INTERACTIVE, 0);
    }
}

#[cfg(target_os = "linux")]
pub(crate) fn pin_thread(core_id: usize) {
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
pub(crate) fn pin_thread(core_id: usize) {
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
