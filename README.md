# P99 Latency of Interthreads Communication by Channel

# Goal
In a [reddit post](https://www.reddit.com/r/rust/comments/oaxrqi/why_does_sending_a_single_message_take_so_long/), the OP claim that sending messages between threads costs 50us. I suppose that the 50us he/she claimed is P50 latency which is the average inter-thread latency. In low-latency environment this 50us is not acceptable for inter-thread communication. Therefore, I am going to test and optimize how to achive sub-us interthread communication by using crossbeam bounded channel and cache alignment/padding, or othere techniques.


# P50 vs P99 Latencies in Linux (Dockerized w/ Disruptor)
![P99(Green) vs P50(Yellow) Latency Graph. In most of the time P99 latency is mostly sub 100ns and the P50 is even smaller](assets/p99_thread_pin_disruptor_linux.png)

# P50 vs P99 Latencies in Linux (Dockerized w/ Crossbeam channel)
![P99(Green) vs P50(Yellow) Latency Graph. In most of the time P99 latency is around hundred of nano seconds execept the initialization and wakeup at the end.](assets/p99_thread_pin_linux.png)




# P50 vs P99 Latencies in MacOS Apple Silicon
![P99(Green) vs P50(Yellow) Latency Graph. In most of the time P99 latency is around hundred of nano second.](assets/p99_thread_pin_macos.png)




# Optimization Techniques
- Cache Padding
- Cache Alignment
- Thread Pinning (for P-core in Apple Silicon)
- Crossbeam FIFO bounded channel as SPSC pattern
- jemalloc custom allocator
- Busy Spinning strategy -> CPU 100% Full load for low-latency


# MacOS P-Core Pinning in Apple Silicon
Unlike Windows/Linux, there is no thread pinning in MacOS. So we cannot keep the cache hot if the scheduler assigning threads to different cores. However, to improve the overall performance we can assign the core to Performance Core(P-core) instead of Efficient Core(E-core). To do such pinning we need to use Apple Quality of Service(QoS) API to adjust CPU scheduler and IO priorities of tasks. A detailed description of QoS can be found in {Apple Documentation](https://developer.apple.com/library/archive/documentation/Performance/Conceptual/power_efficiency_guidelines_osx/PrioritizeWorkAtTheTaskLevel.html). If we want to achieve thread pinning on P-cores, we must use `User-Interactive` QoS class and with priority 0. In Rust, we can do such pinning using
```rust
#[cfg(target_os = "macos")]
fn set_mac_os_qos() {
    unsafe {
        libc::pthread_set_qos_class_self_np(
            libc::qos_class_t::QOS_CLASS_USER_INTERACTIVE,
            0 // 0 means higest priority
        );
    }
}
```

# Linux Thread Pinning
As MacOS does not provide an API to directly pinning threads, we decide to run the Rust app inside the docker container and within Linux. The result is pretty surprising, there are no plateau and less spikes in P99 latency graph. It may suggest that Linux thread pinning is more efficient than MacOS QoS pinning to P-cores. In MacOS even pinning to P-cores, the scheduler may assign different P-core to run and that is a cache miss! This will introduce latency.

References:
- [Apple Documentation of Quality of Service](https://developer.apple.com/library/archive/documentation/Performance/Conceptual/power_efficiency_guidelines_osx/PrioritizeWorkAtTheTaskLevel.html)
- [Chinese Tech Forum post of Apple GCD Dispatch of MacOS]https://blog.csdn.net/u011374318/article/details/88142069


# Tech Stack
- Prometheus (Metrics Data Storage)
- Grafana (Metric Visualization)



# Run Test (Native MasOS)
1. Start Prometheus and Grafana Service using Docker `docker-compose up --build -d`
2. Login to Grafana (default AC/PW: admin)
3. Inside Grafana config the data source from Prometheus `http://prometheus:9090`
4. In Grafana Dashboard, create a dashboard with PromQL `histogram_quantile(0.99, rate(message_latency_seconds_bucket[1m]))` to query the P99 latency
5. run `cargo run --release` to run the Rust app natively on MacBook (Dont use Docker to run for raw power consideration)
6. In Grafana dashboard you should see the P99 data

# Run Test (Use Linux in Docker)
1. Run everything as describe in MacOS section
2. Build docker image using `docker build -t thread_pinning .`
3. Run docker image using `docker run --rm -p 9090:9090 thread_pinning`
