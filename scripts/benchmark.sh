#!/bin/sh
set -eu
wrapped=${1:-"$HOME/.local/bin/git"}
for git in /usr/bin/git "$wrapped"; do
 /usr/bin/time -v "$git" status --porcelain >/dev/null
 strace -c -e trace=%file "$git" status --porcelain >/dev/null
done
hyperfine --shell=none --warmup 5 --runs 50 '/usr/bin/git status --porcelain' "$wrapped status --porcelain" --export-json overhead.json
