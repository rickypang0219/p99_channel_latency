mod crossbeam;
mod disruptor;
mod metrics;
mod prototype_disruptor;
mod raw_disruptor;
mod thread_pinning;

// #[global_allocator]
// static ALLOC: jemallocator::Jemalloc = jemallocator::Jemalloc;

#[global_allocator]
static ALLOC: mimalloc::MiMalloc = mimalloc::MiMalloc;

fn main() {
    metrics::start_metrics_server();
    // crossbeam::run_benchmark();
    disruptor::run_benchmark();
    // prototype_disruptor::run_benchmark();

    // Keep alive to serve metrics
    println!("Benchmark finished. Press Ctrl+C to exit.");
    std::thread::park();
}
