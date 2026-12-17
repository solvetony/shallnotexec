#!/bin/sh
set -eu
bin=${PREFIX:-"$HOME/.local"}/bin
if [ "${1:-}" = uninstall ]; then
 [ "$(readlink "$bin/git")" = shallnotexec ]
 rm "$bin/git" "$bin/shallnotexec"
 exit
fi
[ "$(command -v git)" = /usr/bin/git ] || { echo 'Expected /usr/bin/git before installation' >&2; exit 1; }
mkdir -p "$bin"
[ ! -e "$bin/shallnotexec" ] && [ ! -L "$bin/shallnotexec" ] || exit 1
install -m755 "${1:-dist/shallnotexec}" "$bin/shallnotexec"
trap 'rm -f "$bin/shallnotexec"' EXIT
ln -s shallnotexec "$bin/git"
trap 'rm -f "$bin/git" "$bin/shallnotexec"' EXIT
hash -r
[ "$(command -v git)" = "$bin/git" ]
"$bin/shallnotexec" doctor
trap - EXIT
