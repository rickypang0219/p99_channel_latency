use lazy_static::lazy_static;
use prometheus::{Encoder, Histogram, TextEncoder, exponential_buckets, register_histogram};
use std::thread;
use tiny_http::{Header, Response, Server};

lazy_static! {
    pub static ref LATENCY_HISTOGRAM: Histogram = register_histogram!(
        "message_latency_seconds",
        "Latency of message passing in seconds",
        exponential_buckets(1e-7, 2.0, 20).unwrap()
    )
    .unwrap();
}

pub fn start_metrics_server() {
    thread::spawn(|| {
        let server = Server::http("0.0.0.0:9090").unwrap();
        println!("Metrics server listening on http://0.0.0.0:9090/metrics");

        for request in server.incoming_requests() {
            if request.url() == "/metrics" {
                let mut buffer = vec![];
                let encoder = TextEncoder::new();
                let metric_families = prometheus::gather();
                encoder.encode(&metric_families, &mut buffer).unwrap();

                let header =
                    Header::from_bytes(&b"Content-Type"[..], &b"text/plain; version=0.0.4"[..])
                        .unwrap();

                let response = Response::from_data(buffer).with_header(header);

                request.respond(response).unwrap();
            } else {
                let response = Response::from_string("Not found").with_status_code(404);
                request.respond(response).unwrap();
            }
        }
    });
}
