#!/bin/sh
set -eu
dest=features/shallnotexec
cp scripts/install.sh "$dest/setup.sh"
for pair in amd64:x86_64 arm64:aarch64; do
 docker buildx build --platform "linux/${pair%:*}" -f docker/Dockerfile --output type=local,dest=dist .
 mv dist/shallnotexec "$dest/shallnotexec-${pair#*:}"
done
