# Escova 15 online server (crates/server).
#
# Only the `escova-server` package is built, so none of the game client's system
# libraries (audio, graphics) are needed; the rest of the workspace is copied only
# because Cargo reads every member's manifest.

FROM rust:1-slim AS build
WORKDIR /src
COPY . .
RUN cargo build --locked --release -p escova-server \
 && cp target/release/escova-server /escova-server

FROM debian:stable-slim
RUN apt-get update \
 && apt-get install -y --no-install-recommends ca-certificates \
 && rm -rf /var/lib/apt/lists/* \
 && useradd --system --uid 10001 --create-home --home-dir /home/escova escova
COPY --from=build /escova-server /usr/local/bin/escova-server
USER escova
# DATA_FILE (used only without DATABASE_URL) defaults to ./escova-data.json, i.e. here.
WORKDIR /home/escova
ENV PORT=7515 RUST_LOG=info
EXPOSE 7515
CMD ["escova-server"]
