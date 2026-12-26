FROM rust:1-slim-bookworm AS build
RUN apt-get update && apt-get install -y --no-install-recommends gcc libc6-dev && rm -rf /var/lib/apt/lists/*
WORKDIR /src
COPY server/ .
RUN cargo build --release --locked && cp "$(find target -name freemdm -type f -perm -u+x | head -1)" /freemdm

FROM debian:bookworm-slim
RUN useradd --system --uid 10001 freemdm && install -d -o freemdm /data
COPY --from=build /freemdm /usr/local/bin/freemdm
ENV FREEMDM_DATA=/data FREEMDM_PORT=8080
USER freemdm
VOLUME /data
EXPOSE 8080
HEALTHCHECK --interval=30s --timeout=6s CMD ["freemdm", "healthcheck"]
CMD ["freemdm", "run"]
