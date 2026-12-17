#!/bin/sh
set -eu
cd "$(dirname "$0")"
case "$MODE" in enforcement|audit) ;; *) exit 1;; esac
mkdir /etc/shallnotexec
printf '{"version":1,"mode":"%s"}\n' "$MODE" > /etc/shallnotexec/policy.json
PREFIX=/usr/local sh setup.sh "./shallnotexec-$(uname -m)"
