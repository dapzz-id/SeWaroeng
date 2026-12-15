FROM rust:1-bookworm AS builder

WORKDIR /app
COPY Cargo.toml ./
RUN mkdir src && echo "fn main() {}" > src/main.rs && cargo build --release || true
COPY src ./src
RUN touch src/main.rs && cargo build --release

FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates curl && rm -rf /var/lib/apt/lists/*
RUN useradd --system --uid 1001 --create-home appuser

WORKDIR /app
COPY --from=builder /app/target/release/sewaroeng-backend-v2 /usr/local/bin/sewaroeng-backend-v2
USER appuser

EXPOSE 8080
ENTRYPOINT ["/usr/local/bin/sewaroeng-backend-v2"]
