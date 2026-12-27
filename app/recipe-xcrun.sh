#!/bin/bash
set -eu
if [[ ${1-} == swiftc || ( ${1-} == --sdk && ${2-} == macosx && ${3-} == swiftc ) ]]; then
  # Until 2027-06-27: check whether Exact draws circular borders on macOS.
  # At capsule radii Core Animation's continuous stroke draws a spur on each end.
  # Use circular arcs on outlined Mac controls. Leave the Exact checkout intact.
  inputs=()
  for input in "$@"; do
    case "$input" in
      */host/macos/swift/Field.swift)
        # Until 2027-06-27: revisit when Exact supports form traversal in multiline fields.
        # Ferry uses these for prose. Leave Return and composed text to AppKit.
        copy="${0%/*}/Field.swift"
        /usr/bin/sed '/^class SceneTextAreaView: NSTextView {/a\
  override func insertTab(_ sender: Any?) {\
    guard !hasMarkedText(), let window else { return super.insertTab(sender) }\
    window.selectKeyView(following: self)\
  }\
  override func insertBacktab(_ sender: Any?) {\
    guard !hasMarkedText(), let window else { return super.insertBacktab(sender) }\
    window.selectKeyView(preceding: self)\
  }
' "$input" > "$copy"
        /usr/bin/grep -qF 'window.selectKeyView(following: self)' "$copy" || { echo "Check Exact’s Mac note editor" >&2; exit 1; }
        input="$copy" ;;
      */host/macos/swift/Borders.swift)
        copy="${0%/*}/Borders.swift"
        /usr/bin/sed '/^    if radius > 0 && target.cornerCurve != curve /i\
    let curve: CALayerCornerCurve = width > 0 ? .circular : curve
' "$input" > "$copy"
        /usr/bin/grep -qF 'width > 0 ? .circular : curve' "$copy" || { echo "Check Exact’s Mac border renderer" >&2; exit 1; }
        input="$copy" ;;
    esac
    inputs+=("$input")
  done
  set -- "${inputs[@]}"
  if [[ -z ${FERRY_SOURCE_ROOT:-} ]]; then exec /usr/bin/xcrun "$@"; fi
  # Exact compiles LocalFerry and ExactHost with different driver arguments.
  # Swift records input paths even for some implicit runtime checks.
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
