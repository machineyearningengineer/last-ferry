# Sourced by town.sh after the first wave. Home 2 kept a copy and now forwards its port.
# Learn both providers through the actual client. Only the signed list should arrive yet.
queue() {
  timeout 90 ip netns exec "h$1" ./ferry copy "$(cat "$3.link")" "$2.got" --later \
    --keep-free 0 --data "$2.data" --json >"$2.queue" 2>&1
  grep -q '"left":1[,}]' "$2.queue"
  grep -q '"bytes_fetched":0[,}]' "$2.queue"
  test -z "$(find "$2.got" -name '*.cbz')"
}
resume() {
  timeout 180 ip netns exec "h$1" ./ferry resume "$2.got" --keep-free 0 --data "$2.data" --json >"$2.resume" 2>&1
}
complete() {
  grep -q '"copied":1[,}]' "$1.resume"
  grep -q '"bytes_fetched":4194304[,}]' "$1.resume"
  grep -q '"left":0[,}]' "$1.resume"
  cmp "$first" "$(find "$1.got" -name '*.cbz')"
}
stop_server() {
  pid=$(cat "$1.server")
  kill -TERM "$pid"
  wait "$pid" 2>/dev/null || test "$?" = 143
  if ip netns exec "$1" nc -z "$2" 7000 2>/dev/null; then
    echo "$1 is still serving" >&2
    exit 1
  fi
}
blocked() {
  status=0
  resume 3 waiting || status=$?
  test "$status" = 2
  test -z "$(find waiting.got -name '*.cbz')"
  ip netns exec h3 ./ferry coming waiting.got --data waiting.data --json >waiting.queue
  grep -q '"pages":16[,}]' waiting.queue
}

# A control knows only the original. A late reader waits until the outage has lasted long enough.
queue 3 waiting 3
queue 3 late 3
queue 3 late neighbour
readers=$(seq 3 "$((n + 1))")
# Stage a few lists together. Nobody starts fetching pages until every reader is ready.
batch=
for i in $readers; do
  invite h2 203.0.113.2 "other$i"
  (queue "$i" "wave$i" "$i"; queue "$i" "wave$i" "other$i") &
  batch="$batch $!"
  if [ "$(( (i - 2) % 8 ))" = 0 ]; then
    for job in $batch; do wait "$job"; done
    batch=
  fi
done
for job in $batch; do wait "$job"; done

stop_server sam 203.0.113.200
sleep "$outage" &
timer=$!
echo "Original offline for at least $outage seconds. Starting $((n - 1)) queued copies together"
for i in $readers; do
  resume "$i" "wave$i" &
  echo "$!" >"wave$i.pid"
done
blocked
failed=0
for i in $readers; do
  if wait "$(cat "wave$i.pid")"; then
    complete "wave$i"
  else
    code=$?
    failed=$((failed + 1))
    if [ "$failed" -le 3 ]; then
      echo "Home $i failed to resume from its neighbour (exit $code)" >&2
      tail -n 1 "wave$i.resume" | sed -E 's/[a-z]+:\/\/[^ ]+/<address>/g; s/[[:xdigit:]]{32,}/<id>/g' >&2
    fi
  fi
done
echo "$failed failed out of $((n - 1)) queued copies"
# Include the relay’s packet drops, even on a failed wave.
ip netns exec r2 tc -s qdisc show dev wan
test "$failed" = 0
wait "$timer"
resume 3 late
complete late
echo "Every reader with a second source got the original bytes, including the late arrival"

# Neither server can answer. The queue must still be there when the original returns.
stop_server h2 192.168.1.2
blocked
start sam 203.0.113.200
resume 3 waiting
complete waiting
echo "The isolated reader kept its queue through two failures and finished after the restart"

# Two hosts share one provider bridge. Lose the entire uplink while both processes stay up.
ip link add provider type bridge
ip link set provider up
ip link add uplink type veth peer name transit
ip link set uplink master provider up
ip link set transit master net0 up
outside twin 201
share twin 203.0.113.201 "$first"
for host in sam twin; do
  ip link set "o$host" nomaster
  ip link set "o$host" master provider
done
invite twin 203.0.113.201 twin
for reader in stranded independent; do
  queue 3 "$reader" 3
  queue 3 "$reader" twin
done
start h2 192.168.1.2
queue 3 independent neighbour
ip link set uplink down
for host in sam twin; do kill -0 "$(cat "$host.server")"; done
status=0
resume 3 stranded || status=$?
test "$status" = 2
test -z "$(find stranded.got -name '*.cbz')"
resume 3 independent
complete independent
ip link set uplink up
resume 3 stranded
complete stranded
echo "Two servers lost one shared uplink. The independent copy worked and the stranded queue recovered"
