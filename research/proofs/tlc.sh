# Fetches TLC once and checks it's the one we expect. `. tlc.sh` sets `work` and `tlc`.
work=${WORK:-$(mktemp -d)}; jar="$work/tla2tools.jar"
[ -f "$jar" ] || curl -sSfLo "$jar" https://github.com/tlaplus/tlaplus/releases/download/v1.7.4/tla2tools.jar
echo "936a262061c914694dfd669a543be24573c45d5aa0ff20a8b96b23d01e050e88  $jar" | shasum -a 256 -c - >/dev/null
tlc() { "${JAVA:-java}" -XX:+UseParallelGC -cp "$jar" tlc2.TLC -workers auto "$@"; }
