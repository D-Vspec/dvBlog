# 1. Build stage
FROM rust:1.78 as builder

WORKDIR /app
COPY . .

RUN cargo build --release

# 2. Runtime stage
FROM debian:bookworm-slim

# Install ca-certificates in case HTTPS is needed
RUN apt-get update && apt-get install -y ca-certificates && rm -rf /var/lib/apt/lists/*

# Copy built binary
COPY --from=builder /app/target/release/blog /usr/local/bin/blog

# Copy content and templates
COPY templates/ /app/templates/
COPY markdown/ /app/markdown/

WORKDIR /app
EXPOSE 8000

CMD ["blog"]

