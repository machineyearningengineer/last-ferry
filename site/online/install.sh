#!/bin/sh
# Installs ferry on Mac or Linux:  curl -fsSL https://lastferry.page/install.sh | sh
# It fetches one program from GitHub, checks its SHA-256 and build attestation, then puts it in ~/.local/bin. It never asks for a password.
#   FERRY_DIR=/some/folder   puts it somewhere else
#   FERRY_TAG=v0.1.0         picks a build. Otherwise it's the newest release, or last night's build until there is one
#   FERRY_EDGE=1             picks last night's build
# To update, run `ferry update`, which is this same script. To remove it, delete the file.
set -eu

stop() { echo "ferry: $*" >&2; exit 1; }
# Colours only for a person at a terminal who hasn't asked for none.
if [ -t 1 ] && [ -z "${NO_COLOR:-}" ]; then sail=$(printf '\033[38;5;221m') quiet=$(printf '\033[2m') plain=$(printf '\033[0m'); else sail='' quiet='' plain=''; fi
get() { curl -fsSL --proto '=https' --retry 3 "$@"; }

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
  if [ "${1%%-*}" = "${2%%-*}" ]; then case "$1/$2" in *-*/*-*) return 1 ;; *-*/*) return 0 ;; *) return 1 ;; esac; fi
  [ "$(printf '%s\n%s\n' "${1%%-*}" "${2%%-*}" | sort -t. -k1,1n -k2,2n -k3,3n | head -n 1)" = "${1%%-*}" ]
}

# Everything is in here, so a download that's cut short does nothing.
main() {
  code=https://github.com/machineyearningengineer/last-ferry
  dir=${FERRY_DIR:-$HOME/.local/bin}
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
  have=${FERRY_HAVE:-}
  if [ -z "$tag" ] && [ -z "${FERRY_EDGE:-}" ]; then
    # GitHub sends /releases/latest to the newest full release, or to the plain list if there isn't one.
    tag=$(get -o /dev/null -w '%{url_effective}' "$code/releases/latest" | sed -n 's|.*/releases/tag/||p')
    # You may be past that one already: you're on edge, or it's a fix for an older version. Then look through them all.
    if [ -n "$tag" ] && [ -n "$have" ] && older "${tag#v}" "$have"; then tag=; fi
  fi
  if [ -z "$tag" ]; then
    # The highest number wins, then a release over its edge builds, then whichever was published last. GitHub doesn't promise an order.
    # Somebody on a release only gets an edge build by asking for one.
    steady=; if [ -z "${FERRY_EDGE:-}" ]; then case "$have" in '' | *-*) ;; *) steady=1 ;; esac; fi
    tag=$(get "https://api.github.com/repos/${code#https://github.com/}/releases?per_page=20" | tr ',{' '\n\n' |
      awk -F'"' -v steady="$steady" '$1 !~ /^ *$/ { next } $2 == "tag_name" { tag = $4 }
        $2 == "published_at" && tag ~ /^v[0-9]/ { edge = tag ~ /-/; if (edge && steady) next
          n = substr(tag, 2); sub(/-.*/, "", n); split(n, v, "."); print v[1], v[2], v[3], !edge, $4, tag }' |
      sort -k1,1n -k2,2n -k3,3n -k4,4n -k5 | tail -n 1 | sed 's/.* //')
  fi
  printf '%s' "$tag" | jq -eRs 'test("^v[0-9]+[.][0-9]+[.][0-9]+(-edge[.][0-9]{8,12}[.]g[0-9a-f]{7})?\\z")' >/dev/null ||
    stop "couldn't identify the build tag. Check $code/releases"

  if [ "${tag#v}" = "$have" ]; then echo "You already have $have"; return; fi
  if [ -z "${FERRY_TAG:-}" ] && [ -n "$have" ] && older "${tag#v}" "$have"; then echo "Staying on $have. All I found was ${tag#v}, which is older"; return; fi

  name=ferry-${tag#v}-$target
  tmp=$(mktemp -d)
  trap 'rm -rf "$tmp"' EXIT
  trap 'exit 1' HUP INT TERM
  printf '\n   █████▌%s▐██%s\n   █████ %s███%s\n  ▄▄▄▄▄▄▄▄▄▄▄   Last Ferry\n  ▜█████████▛   %s%s%s\n\n' "$sail" "$plain" "$sail" "$plain" "$quiet" "${tag#v}" "$plain"
  get -o "$tmp/ferry.tar.gz" "$code/releases/download/$tag/$name.tar.gz" || stop "couldn't fetch $name"
  get -o "$tmp/sums" "$code/releases/download/$tag/SHA256SUMS" || stop "couldn't fetch the list of fingerprints"

  want=$(awk -v f="$name.tar.gz" '{ sub(/^\.\//, "", $2) } $2 == f { print $1 }' "$tmp/sums")
  if command -v sha256sum >/dev/null; then came=$(sha256sum "$tmp/ferry.tar.gz"); else came=$(shasum -a 256 "$tmp/ferry.tar.gz"); fi
  [ -n "$want" ] && [ "$want" = "${came%% *}" ] || stop "the download isn't what was published, so nothing was installed"

  verify
  tar -xzf "$tmp/ferry.tar.gz" -C "$tmp"
  "$tmp/$name/ferry" version >/dev/null || stop "it doesn't run on this computer, so nothing was installed"
  mkdir -p "$dir" && [ -w "$dir" ] || stop "I can't write in $dir. Somebody else put it there, so update it the way they did"
  # Put beside the old one, then swapped in one step. A ferry that's running carries on.
  cp "$tmp/$name/ferry" "$dir/.ferry-new"
  chmod 755 "$dir/.ferry-new"
  mv -f "$dir/.ferry-new" "$dir/ferry"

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
