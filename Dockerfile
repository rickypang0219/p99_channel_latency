FROM rust:alpine AS builder

# Install musl-dev/gcc just in case dependencies need C compilation
RUN apk add --no-cache musl-dev gcc make

# Add the target
RUN rustup target add aarch64-unknown-linux-musl

WORKDIR /app
COPY . .

# Build for musl target
RUN cargo build --release --target aarch64-unknown-linux-musl

FROM alpine:latest

WORKDIR /app
COPY --from=builder /app/target/aarch64-unknown-linux-musl/release/p99-channel-test .

CMD ["./p99-channel-test"]
