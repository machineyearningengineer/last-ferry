#!/bin/sh
# Installs ferry on Mac or Linux:  curl -fsSL https://lastferry.page/install.sh | sh
# It fetches one program from GitHub, checks its SHA-256 and build attestation, then puts it in ~/.local/bin. It never asks for a password.
#   FERRY_DIR=/some/folder   puts it somewhere else
#   FERRY_TAG=v0.1.0         picks a build. Otherwise it's the newest release, or last night's build until there is one
#   FERRY_EDGE=1             picks last night's build
# To update, run `ferry update`, which is this same script. To remove it, delete ferry and any .ferry-previous beside it.
set -eu

stop() { echo "ferry: $*" >&2; exit 1; }
# Colours only for a person at a terminal who hasn't asked for none.
if [ -t 1 ] && [ -z "${NO_COLOR:-}" ]; then sail=$(printf '\033[38;5;221m') quiet=$(printf '\033[2m') plain=$(printf '\033[0m'); else sail='' quiet='' plain=''; fi
get() { curl -q -fsSL --proto '=https' --retry 3 "$@"; }

# GitHub's public API needs no login. Pass the public bundle to gh so verification
# never depends on the reader's saved GitHub account or on a token from the shell.
verify() (
  repo=machineyearningengineer/last-ferry
  api=https://api.github.com/repos/$repo
  command -v gh >/dev/null || stop "install GitHub CLI (gh) to verify this build. No sign-in is needed"
  get -o "$tmp/proofs" "$api/attestations/sha256:$want?predicate_type=provenance" || stop "couldn't fetch the build attestation"
  if ! jq -ce '.attestations[0].bundle | objects' "$tmp/proofs" >"$tmp/bundle.json"; then
    # The API can also return a temporary HTTPS URL. Keep it out of command arguments.
    jq -er '.attestations[0].bundle_url | strings | select(startswith("https://")) | "url = " + @json' "$tmp/proofs" >"$tmp/url" ||
      stop "no build attestation was found"
    get --config "$tmp/url" -o "$tmp/bundle.json" || stop "couldn't fetch the build attestation bundle"
  fi
  case "$tag" in
    *-edge.*)
      # Ship builds Edge from a branch and creates a lightweight tag only afterwards.
      get -o "$tmp/ref" "$api/git/ref/tags/$tag" || stop "couldn't check the Edge tag"
      commit=$(jq -er '.object | select(.type == "commit") | .sha | strings | select(test("^[0-9a-f]{40}$"))' "$tmp/ref") ||
        stop "couldn't identify the Edge commit"
      case "$commit" in "${tag##*.g}"*) ;; *) stop "the Edge tag and commit disagree" ;; esac
      set -- --source-digest "$commit" ;;
    *) set -- --source-ref "refs/tags/$tag" ;;
  esac
  unset GH_TOKEN GITHUB_TOKEN GH_ENTERPRISE_TOKEN GITHUB_ENTERPRISE_TOKEN
  GH_HOST=github.com GH_CONFIG_DIR="$tmp/gh" GH_NO_UPDATE_NOTIFIER=1 GH_PROMPT_DISABLED=1 \
    gh attestation verify "$tmp/ferry.tar.gz" --bundle "$tmp/bundle.json" --repo "$repo" \
      --signer-workflow "$repo/.github/workflows/ship.yml" --cert-oidc-issuer https://token.actions.githubusercontent.com \
      --predicate-type https://slsa.dev/provenance/v1 --deny-self-hosted-runners "$@" </dev/null ||
    stop "couldn't verify the Ship workflow for $tag. Nothing was installed"
)

# Whether $1 is an older build than $2. Only the number counts, and an edge build comes before the release with its number.
older() {
  if [ "${1%%-*}" = "${2%%-*}" ]; then
    case "$1/$2" in
      *-edge.*/*-edge.*)
        # Early builds only recorded the day. Do not guess the order within that day.
        a=${1#*-edge.} b=${2#*-edge.}
        a=${a%%.*} b=${b%%.*}
        if [ "${#a}" != "${#b}" ]; then
          a=$(printf '%.8s' "$a"); b=$(printf '%.8s' "$b")
        fi
        [ "$a" -lt "$b" ]; return ;;
      *-*/*) return 0 ;;
      *) return 1 ;;
    esac
  fi
  [ "$(printf '%s\n%s\n' "${1%%-*}" "${2%%-*}" | sort -t. -k1,1n -k2,2n -k3,3n | head -n 1)" = "${1%%-*}" ]
}

# Keep temporary files on the destination volume. Only the process that made
# the directory can clean it up. Never break another running installer's lock.
cleanup() {
  if [ -n "${stage:-}" ]; then
    rm -rf "$stage/test"
    rm -f "$stage/new" "$stage/previous"
    rmdir "$stage"
  fi
  if [ -n "${tmp:-}" ]; then rm -rf "$tmp"; fi
}

# Exercise only a disposable shelf. Older builds must see both the chapter and
# the reading changes written by this build before either executable moves.
check_reader() (
  mkdir "$stage/test" && cd "$stage/test" || exit 1
  home=$(pwd -P) || exit 1
  probe() {
    if command -v timeout >/dev/null 2>&1; then set -- timeout -k 2 10 "$@"; fi
    env -i PATH="$PATH" HOME="$home" CFFIXED_USER_HOME="$home" XDG_DATA_HOME="$home" TMPDIR="$home" \
      "$@" "$home/books" --data "$home/data" --json </dev/null
  }
  mkdir -p "books/Probe/Chapter 1" || exit 1
  # Two one-pixel pages. The second is deliberately identical.
  for n in 1 2; do
    {
      printf '\211\120\116\107\015\012\032\012'
      printf '\000\000\000\015\111\110\104\122\000\000\000\001\000\000\000\001\010\000\000\000\000\072\176\233\125'
      printf '\000\000\000\012\111\104\101\124\170\234\143\140\000\000\000\002\000\001\110\257\244\161'
      printf '\000\000\000\000\111\105\116\104\256\102\140\202'
    } >"books/Probe/Chapter 1/$n.png" || exit 1
  done
  probe ../../ferry look >/dev/null || exit 1
  probe ../../ferry shelf >shelf || exit 1
  release=$(jq -er '.works[0].release | select(test("^[0-9a-f]{64}$"))' shelf) || exit 1
  probe ../../ferry read "$release" --page 2 >/dev/null || exit 1
  probe ../../ferry mark "$release" --page 1 >/dev/null || exit 1
  probe ../new shelf >shelf || exit 1
  jq -es --arg id "$release" 'length == 1 and (.[0].works | length == 1 and
    (.[0] | .release == $id and .page == 2 and .pages == 2))' shelf >/dev/null || exit 1
  check_page() {
    probe "$1" pages "$release" >pages || return 1
    jq -es --arg id "$release" --argjson page "$2" --argjson mark "$3" 'length == 1 and
      (.[0] | .release == $id and .page == $page and .marks == [$mark])' pages >/dev/null
  }
  check_page ../new 2 1 || exit 1
  # A reader can understand existing facts but fail to save new ones. Move
  # backwards and replace a mark, then reopen the result in both versions.
  probe ../new read "$release" --page 1 >/dev/null || exit 1
  probe ../new mark "$release" --page 1 --off >/dev/null || exit 1
  probe ../new mark "$release" --page 2 >/dev/null || exit 1
  check_page ../new 1 2 || exit 1
  check_page ../../ferry 1 2
)

activate() {
  mkdir -p "$dir" && [ -w "$dir" ] || stop "I can't write in $dir. Update it the way it was installed"
  mkdir -m 700 "$dir/.ferry-update" 2>/dev/null ||
    stop "couldn't reserve $dir/.ferry-update. Check for another update or an interrupted install"
  stage=$dir/.ferry-update
  # Another writer may have finished while this process was downloading.
  if [ -n "${FERRY_RUNNING:-}" ]; then
    [ ! -L "$dir/ferry" ] || stop "the installation changed. Check the path to ferry"
    [ "$("$dir/ferry" version)" = "ferry $FERRY_RUNNING" ] || stop "the installed version changed. Run ferry update --check again"
  fi
  [ ! -d "$dir/ferry" ] && [ ! -d "$dir/.ferry-previous" ] || stop "expected a program file in $dir"
  cp "$1" "$stage/new" || stop "couldn't stage the update. Check free space in $dir"
  cmp -s "$1" "$stage/new" || stop "the staged program differs from the original. Check the disk"
  chmod 755 "$stage/new"
  "$stage/new" version >/dev/null || stop "it doesn't run on this computer, so nothing was installed"
  # A pinned build may also be older when the installed version is unknown.
  if [ -n "${FERRY_RESTORE:-}" ] || {
    [ -n "${FERRY_TAG:-}" ] && [ -f "$dir/ferry" ] && { [ -z "$have" ] || ! older "$have" "${tag#v}"; }
  }; then
    command -v jq >/dev/null || stop "install jq to check the test shelf. Your installed program is unchanged"
    check_reader 2>/dev/null || stop "couldn't verify reading progress on a test shelf. Your installed program is unchanged"
  fi
  if [ -z "${FERRY_RESTORE:-}" ] && [ -n "$have" ] && [ -f "$dir/ferry" ] && ! [ "$dir/ferry" -ef "$dir/.ferry-previous" ]; then
    # A hard link costs no second copy of the installed binary. A failed
    # rename leaves the installed program available at its original path.
    ln "$dir/ferry" "$stage/previous" || stop "couldn't keep a recovery copy. Nothing was installed"
    mv -f "$stage/previous" "$dir/.ferry-previous"
  fi
  mv -f "$stage/new" "$dir/ferry"
}

# Everything is in here, so a download that's cut short does nothing.
main() {
  code=https://github.com/machineyearningengineer/last-ferry
  dir=${FERRY_DIR:-$HOME/.local/bin}
  stage= tmp=
  trap cleanup EXIT
  trap 'exit 1' HUP INT TERM
  have=${FERRY_HAVE:-}
  if [ -n "${FERRY_RESTORE:-}" ]; then
    [ -n "${FERRY_RUNNING:-}" ] && [ ! -L "$dir/.ferry-previous" ] && [ -x "$dir/.ferry-previous" ] || stop "no saved CLI to restore"
    activate "$dir/.ferry-previous"
    echo "Restored the saved CLI. Run ferry version to check it."
    return
  fi
  case "$(uname -s)-$(uname -m)" in
    Darwin-arm64) target=aarch64-apple-darwin ;;
    # An Intel program running on an Apple chip is told it's on Intel.
    Darwin-x86_64) if [ "$(sysctl -n hw.optional.arm64 2>/dev/null)" = 1 ]; then target=aarch64-apple-darwin; else target=x86_64-apple-darwin; fi ;;
    Linux-x86_64 | Linux-amd64) target=x86_64-unknown-linux-musl ;;
    Linux-aarch64 | Linux-arm64) target=aarch64-unknown-linux-musl ;;
    *) stop "there's no build for $(uname -s) on $(uname -m) yet. You can build it yourself: $code" ;;
  esac
  command -v curl >/dev/null || stop "this needs curl"
  command -v jq >/dev/null || stop "install jq to read the public release information"

  tag=${FERRY_TAG:-}
  if [ -z "$tag" ] && [ -z "${FERRY_EDGE:-}" ]; then
    # GitHub sends /releases/latest to the newest full release, or to the plain list if there isn't one.
    latest=$(get -o /dev/null -w '%{url_effective}' "$code/releases/latest") || stop "couldn't check the latest release"
    tag=$(printf '%s\n' "$latest" | sed -n 's|.*/releases/tag/||p')
    # You may be past that one already: you're on edge, or it's a fix for an older version. Then look through them all.
    if [ -z "${FERRY_STABLE:-}" ] && [ -n "$tag" ] && [ -n "$have" ] && older "${tag#v}" "$have"; then tag=; fi
  fi
  if [ -z "$tag" ]; then
    # The highest number wins, then a release over its edge builds, then whichever was published last. GitHub doesn't promise an order.
    # Somebody on a release only gets an edge build by asking for one.
    steady=${FERRY_STABLE:-}; if [ -z "${FERRY_EDGE:-}" ]; then case "$have" in '' | *-*) ;; *) steady=1 ;; esac; fi
    list=$(get "https://api.github.com/repos/${code#https://github.com/}/releases?per_page=20") || stop "couldn't fetch the release list"
    tag=$(printf '%s\n' "$list" | jq -r --arg steady "$steady" '
      if type != "array" then error("expected a release list") else . end |
      map(select(.draft != true and (.published_at | type == "string")) |
          select(.tag_name | strings | test("^v[0-9]+[.][0-9]+[.][0-9]+(-edge[.][0-9]{8,12}[.]g[0-9a-f]{7})?\\z")) |
          select($steady == "" or (.tag_name | contains("-") | not))) |
      max_by([(.tag_name | split("-")[0] | ltrimstr("v") | split(".") | map(tonumber)),
              (.tag_name | contains("-") | not), .published_at]) | .tag_name // empty') ||
      stop "couldn't read the release list"
  fi
  if [ -n "${FERRY_STABLE:-}" ] && [ -z "$tag" ]; then
    stop "no Stable release found. Check $code/releases. Nothing was installed"
  fi
  printf '%s' "$tag" | jq -eRs 'test("^v[0-9]+[.][0-9]+[.][0-9]+(-edge[.][0-9]{8,12}[.]g[0-9a-f]{7})?\\z")' >/dev/null ||
    stop "couldn't identify the build tag. Check $code/releases"

  case "$tag" in
    *-edge.*) channel=Edge; [ -z "${FERRY_STABLE:-}" ] || stop "no Stable release found" ;;
    *) channel=Stable ;;
  esac
  if [ -n "${FERRY_CHECK:-}" ]; then
    case "$have" in
      *-edge.*) echo "Installed: Edge $have" ;;
      "") echo "Installed: none" ;;
      *) echo "Installed: Stable $have" ;;
    esac
    echo "Offered: $channel ${tag#v}"
    echo "Release notes: $code/releases/tag/$tag"
    if [ -n "$have" ] && older "${tag#v}" "$have"; then echo "This is older. You will stay on $have unless you explicitly choose --only $tag."; fi
    echo "Checked at $(date -u '+%Y-%m-%d %H:%M UTC'). Nothing was installed."
    return
  fi
  if [ "${tag#v}" = "$have" ]; then echo "You already have $have"; return; fi
  if [ -z "${FERRY_TAG:-}" ] && [ -n "$have" ] && older "${tag#v}" "$have"; then echo "Staying on $have. All I found was ${tag#v}, which is older"; return; fi

  name=ferry-${tag#v}-$target
  tmp=$(mktemp -d)
  printf '\n   █████▌%s▐██%s\n   █████ %s███%s\n  ▄▄▄▄▄▄▄▄▄▄▄   Last Ferry\n  ▜█████████▛   %s%s%s\n\n' "$sail" "$plain" "$sail" "$plain" "$quiet" "${tag#v}" "$plain"
  get -o "$tmp/ferry.tar.gz" "$code/releases/download/$tag/$name.tar.gz" || stop "couldn't fetch $name"
  get -o "$tmp/sums" "$code/releases/download/$tag/SHA256SUMS" || stop "couldn't fetch the list of fingerprints"

  want=$(awk -v f="$name.tar.gz" '{ sub(/^\.\//, "", $2) } $2 == f { print $1 }' "$tmp/sums")
  if command -v sha256sum >/dev/null; then came=$(sha256sum "$tmp/ferry.tar.gz"); else came=$(shasum -a 256 "$tmp/ferry.tar.gz"); fi
  [ -n "$want" ] && [ "$want" = "${came%% *}" ] || stop "the download isn't what was published, so nothing was installed"

  verify
  tar -xzf "$tmp/ferry.tar.gz" -C "$tmp"
  activate "$tmp/$name/ferry"

  if [ -n "$have" ]; then
    echo "  You had $have. Whatever you're sharing carries on with the new one in a moment."
    echo
    return
  fi

  here=$dir; case "$dir" in "$HOME"/*) here="~${dir#"$HOME"}" ;; esac
  size=$(wc -c <"$dir/ferry" | awk '{ printf "%.1f MB", $1 / 1000000 }')
  echo "  It's aboard: one file, $size, at $here/ferry"
  echo "  ${quiet}Verified SHA-256 and the Ship workflow. Nothing else was added, and nothing is running.$plain"
  echo
  case ":$PATH:" in
    *":$dir:"*) run=ferry ;;
    *)
      run=$here/ferry
      case "${SHELL:-}" in */zsh) rc='~/.zshrc' ;; */bash) rc='~/.bashrc' ;; *) rc='~/.profile' ;; esac
      echo "  To type just ferry from now on, run this and open a new window:"
      echo "  echo 'export PATH=\"$dir:\$PATH\"' >> $rc"
      echo
      ;;
  esac
  echo "  Start with:  $run"
  echo
}
main "$@"
