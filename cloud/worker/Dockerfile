# Headless `viv` for a cloud machine. Build from the repository root:
#   docker build -f cloud/worker/Dockerfile -t viv-worker .
FROM rust:1.96-bookworm AS build
RUN apt-get update && apt-get install -y --no-install-recommends \
    pkg-config cmake clang libasound2-dev libdbus-1-dev
WORKDIR /src
COPY . .
RUN cargo build --release --locked -p vivianne-cli

FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y --no-install-recommends \
    ca-certificates git bubblewrap libasound2 libdbus-1-3 \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --create-home --uid 10001 viv \
    && mkdir -p /data /work && chown viv:viv /data /work
COPY --from=build /src/target/release/viv /usr/local/bin/viv
USER viv
ENV VIV_HOME=/data
VOLUME ["/data"]
WORKDIR /work
ENTRYPOINT ["viv"]
# Jobs from the phone, for when no computer of the person's is on.
CMD ["work", "--cloud"]
