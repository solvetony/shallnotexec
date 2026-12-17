FROM shallnotexec:local AS dist
FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y --no-install-recommends git && rm -rf /var/lib/apt/lists/*
COPY --from=dist /shallnotexec /tmp/shallnotexec
COPY scripts/install.sh /tmp/install.sh
RUN PREFIX=/usr/local sh /tmp/install.sh /tmp/shallnotexec && rm /tmp/install.sh /tmp/shallnotexec
