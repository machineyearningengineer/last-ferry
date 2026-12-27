#!/bin/bash
# Exact invokes xcrun for both compilation and linking. Only adjust its
# Swift 5 Mac host and final Mac link. Preserve the argument vector intact.
set -eu
if [[ ${1-} == --sdk && ${2-} == macosx && ${3-} == swiftc ]]; then
  previous=
  for arg in "$@"; do
    if [[ $previous == -module-name && $arg == ExactHost ]]; then
      set -- "$@" -enable-upcoming-feature ConciseMagicFile
    elif [[ $previous == -Xlinker && $arg == -dead_strip ]]; then
      set -- "$@" -Xlinker -S
    fi
    previous=$arg
  done
fi
exec /usr/bin/xcrun "$@"
