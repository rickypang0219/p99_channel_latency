# P99 Latency of Interthreads Communication by Channel

# Goal
In a [reddit post](https://www.reddit.com/r/rust/comments/oaxrqi/why_does_sending_a_single_message_take_so_long/), the OP claim that sending messages between threads costs 50us. I suppose that the 50us he/she claimed is P50 latency which is the average inter-thread latency. In low-latency environment this 50us is not acceptable for inter-thread communication. Therefore, I am going to test and optimize how to achive sub-us interthread communication by using crossbeam bounded channel and cache alignment/padding, or othere techniques.

# Perforamce P50 vs P99
![P99(Green) vs P50(Yellow) Latency Graph. In most of the time P99 latency is around hundred of nano second.](assets/p99_grafana.png)



# Optimization
- Cache Padding
- Cache Alignment
- Thread Pinning (for P-core in Apple Silicon)
- Crossbeam FIFO bounded channel as SPSC pattern
- jemalloc custom allocator
- Busy Spinning strategy -> CPU 100% Full load for low-latency


# Tech Stack
- Prometheus (Metrics Data Storage)
- Grafana (Metric Visualization)


# Run Test
1. Start Prometheus and Grafana Service using Docker `docker-compose up --build -d`
2. Login to Grafana (default AC/PW: admin)
3. Inside Grafana config the data source from Prometheus `http://prometheus:9090`
4. In Grafana Dashboard, create a dashboard with PromQL `histogram_quantile(0.99, rate(message_latency_seconds_bucket[1m]))` to query the P99 latency
5. run `cargo run --release` to run the Rust app natively on MacBook (Dont use Docker to run for raw power consideration)
6. In Grafana dashboard you should see the P99 data
