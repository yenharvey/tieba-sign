# Stage 1: Build
FROM ubuntu:24.04 AS builder

RUN apt-get update && apt-get install -y --no-install-recommends \
    curl \
    ca-certificates \
    build-essential \
    cmake \
    pkg-config \
    libclang-dev \
    libsqlite3-dev \
    && rm -rf /var/lib/apt/lists/*

RUN curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | \
    sh -s -- -y --default-toolchain 1.95.0 --no-modify-path
ENV PATH="/root/.cargo/bin:${PATH}"

WORKDIR /app
COPY . .

RUN cargo build --release --bin tieba-sign

# Stage 2: Runtime
FROM ubuntu:24.04 AS runtime

RUN apt-get update && apt-get install -y --no-install-recommends \
    ca-certificates \
    libsqlite3-0 \
    tzdata \
    && rm -rf /var/lib/apt/lists/*

WORKDIR /app

COPY --from=builder /app/target/release/tieba-sign /app/tieba-sign
COPY --from=builder /app/config /app/config

RUN mkdir -p /app/data /app/logs

ENV TZ=Asia/Shanghai \
    TIEBA_SIGN__APP__DATA_DIR=/app/data \
    TIEBA_SIGN__DATABASE__PATH=/app/data/tieba-sign.db \
    TIEBA_SIGN__LOGGING__DIR=/app/logs

ENTRYPOINT ["/app/tieba-sign"]
CMD ["daemon", "--run-on-start"]
