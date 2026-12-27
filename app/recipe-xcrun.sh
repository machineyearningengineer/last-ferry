#!/bin/bash
# Exact compiles LocalFerry and ExactHost with different driver arguments.
# Swift records input paths even for some implicit runtime checks.
set -eu
if [[ ${1-} == swiftc || ( ${1-} == --sdk && ${2-} == macosx && ${3-} == swiftc ) ]]; then
  previous=
  for arg in "$@"; do
    if [[ $previous == -module-name && ( $arg == ExactHost || $arg == LocalFerry ) ]]; then
      cd "$FERRY_SOURCE_ROOT"
      inputs=()
      for input in "$@"; do
        case "$input" in
          "$FERRY_SOURCE_ROOT"/*.swift) input="./${input#"$FERRY_SOURCE_ROOT"/}" ;;
        esac
        inputs+=("$input")
      done
      exec /usr/bin/xcrun "${inputs[@]}"
    elif [[ $previous == -Xlinker && $arg == -dead_strip ]]; then
      # Omit local archive paths and timestamps in linker debug records.
      exec /usr/bin/xcrun "$@" -Xlinker -S
    fi
    previous=$arg
  done
fi
exec /usr/bin/xcrun "$@"
