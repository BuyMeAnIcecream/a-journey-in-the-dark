# Builds the game server for hosting (Railway, or any Docker host).
# The server reads game_config.toml, client/ and assets/ by relative path, so they sit
# next to the binary in /app. It listens on $PORT (Railway sets it), else 3000.

FROM rust:1-slim-bookworm AS build
WORKDIR /app
# Cargo.lock is gitignored, so it may be missing: cargo then resolves the versions afresh
COPY Cargo.toml Cargo.lock* ./
COPY src ./src
# index.html is compiled into the binary (include_str!)
COPY client ./client
RUN cargo build --release

FROM debian:bookworm-slim
WORKDIR /app
COPY --from=build /app/target/release/a-journey-in-the-dark /app/server
COPY game_config.toml ./
COPY client ./client
COPY assets ./assets
CMD ["/app/server"]
