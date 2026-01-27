mod crossbeam;
mod disruptor;
mod thread_pinning;

mod metrics;

#[global_allocator]
static ALLOC: jemallocator::Jemalloc = jemallocator::Jemalloc;

fn main() {
    metrics::start_metrics_server();
    // crossbeam::run_benchmark();
    disruptor::run_benchmark();

    // Keep alive to serve metrics
    println!("Benchmark finished. Press Ctrl+C to exit.");
    std::thread::park();
}
