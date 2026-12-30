# syntax=docker/dockerfile:1
# Build the online server only. Render needs linux/amd64:
# docker build --platform linux/amd64 -t cutaway-server .

# Compile on the builder's native CPU, then copy a binary that matches the image platform.
FROM --platform=$BUILDPLATFORM rust:1.99-bookworm AS builder
ARG TARGETARCH
WORKDIR /src

RUN apt-get update -y \
    && apt-get install -y --no-install-recommends ca-certificates gcc-x86-64-linux-gnu libc6-dev-amd64-cross \
    && rm -rf /var/lib/apt/lists/* \
    && rustup target add x86_64-unknown-linux-gnu

COPY Cargo.toml Cargo.lock ./
COPY sim ./sim
COPY server ./server
COPY src ./src

ENV CARGO_TERM_COLOR=always
ENV CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_LINKER=x86_64-linux-gnu-gcc
RUN if [ "$TARGETARCH" = "amd64" ]; then \
      cargo build --release --locked -p cutaway-server --target x86_64-unknown-linux-gnu \
      && cp target/x86_64-unknown-linux-gnu/release/cutaway-server /cutaway-server; \
    else \
      cargo build --release --locked -p cutaway-server \
      && cp target/release/cutaway-server /cutaway-server; \
    fi

FROM debian:bookworm-slim AS runner
LABEL org.opencontainers.image.source="https://github.com/Bujupah/Cutaway"
RUN apt-get update -y \
    && apt-get install -y --no-install-recommends ca-certificates \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --system --uid 1001 --home /app --shell /usr/sbin/nologin cutaway

WORKDIR /app
COPY --from=builder /cutaway-server /app/cutaway-server
RUN chown -R cutaway:cutaway /app

ENV HOST=0.0.0.0
ENV PORT=10000
EXPOSE 10000
USER cutaway
CMD ["/app/cutaway-server"]
