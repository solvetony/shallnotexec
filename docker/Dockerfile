FROM rust:1-alpine AS build
RUN apk add --no-cache musl-dev
WORKDIR /build
COPY Cargo.* ./
COPY src src
COPY policies policies
RUN cargo build --locked --release
FROM scratch
COPY --from=build /build/target/release/shallnotexec /shallnotexec
