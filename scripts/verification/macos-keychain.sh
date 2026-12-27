#!/bin/sh
set -eu
if [ "$#" -ne 1 ] || [ "$1" != "--temporary" ] || [ "$(uname -s)" != "Darwin" ]; then
  echo 'Usage on macOS: sh scripts/verification/macos-keychain.sh --temporary' >&2
  exit 2
fi
umask 077
dir=$(mktemp -d "${TMPDIR:-/tmp}/yukon-keychain.XXXXXXXX")
cleanup() {
  rm -f "$dir/check"
  rmdir "$dir"
}
trap cleanup EXIT
trap 'exit 1' HUP INT TERM
xcrun clang -fobjc-arc -Wall -Wextra -Werror -Wno-deprecated-declarations \
  -framework Foundation -framework LocalAuthentication -framework Security \
  "$(dirname "$0")/macos-keychain.m" -o "$dir/check"
"$dir/check" --temporary
