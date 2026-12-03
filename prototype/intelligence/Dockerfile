FROM rust:1-bookworm AS build
WORKDIR /src
COPY . .
RUN cargo build --release
FROM debian:bookworm-slim
RUN useradd --system --uid 10001 starq && mkdir /data && chown starq /data
COPY --from=build /src/target/release/starq-intelligence /usr/local/bin/
USER starq
WORKDIR /data
ENTRYPOINT ["/usr/local/bin/starq-intelligence"]
