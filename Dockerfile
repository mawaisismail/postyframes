FROM rust:1.100.1-bookworm AS build
WORKDIR /src
COPY . .
RUN rustup toolchain install --no-self-update
RUN cargo build --release --locked

FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y --no-install-recommends ffmpeg ca-certificates && rm -rf /var/lib/apt/lists/* && mkdir -p /cache /films && chmod 777 /cache /films
COPY --from=ghcr.io/astral-sh/uv:0.9 /uv /usr/local/bin/uv
COPY --from=build /src/target/release/postyframes /usr/local/bin/postyframes
ENV HOME=/cache UV_CACHE_DIR=/cache/uv UV_PYTHON_INSTALL_DIR=/cache/python HF_HOME=/cache/models PF_STORE=/cache/store
VOLUME /cache
WORKDIR /films
USER 1000
ENTRYPOINT ["postyframes"]
