#!/bin/sh
# Only run inside the disposable container made by run.sh.
set -eu
cd /town
n=$1
[ "$n" -ge 2 ] && [ "$n" -le 100 ] || { echo "Use 2 to 100 homes" >&2; exit 1; }
homes=$(seq 2 "$((n + 1))")
ip link add net0 type bridge
ip link set net0 up
outside() {
  ip netns add "$1"
  ip link add "o$1" type veth peer name wan netns "$1"
  ip link set "o$1" master net0 up
  ip -n "$1" addr add "203.0.113.$2/24" dev wan
  ip -n "$1" link set wan up
  ip -n "$1" link set lo up
}
home() {
  r=r$1 h=h$1
  outside "$r" "$1"
  ip netns add "$h"
  ip -n "$r" link add lan type veth peer name eth0 netns "$h"
  ip -n "$r" addr add 192.168.1.1/24 dev lan
  ip -n "$r" link set lan up
  ip -n "$h" addr add 192.168.1.2/24 dev eth0
  ip -n "$h" link set eth0 up
  ip -n "$h" link set lo up
  ip -n "$h" route add default via 192.168.1.1
  ip netns exec "$r" sh -ec '
    # ip netns exec gives this router its own mount namespace.
    mount -t proc proc /proc
    echo 1 >/proc/sys/net/ipv4/ip_forward
    iptables -t nat -A POSTROUTING -o wan -j MASQUERADE
    iptables -A FORWARD -i wan -m state --state NEW -j DROP
    tc qdisc add dev wan root netem delay 20ms rate 100mbit'
}
share() {
  mkdir "$1"
  cp -p "$3" "$1/"
  start "$1" "$2"
}
start() {
  ip netns exec "$1" ./ferry share "$1" --port 7000 --network --data "$1.data" >"$1.log" 2>&1 &
  echo "$!" >"$1.server"
  for _ in $(seq 100); do
    if ip netns exec "$1" nc -z "$2" 7000 2>/dev/null; then return; fi
    sleep 0.1
  done
  echo "$1 did not start" >&2
  exit 1
}
invite() {
  ip netns exec "$1" ./ferry invite "home $3" "$1" --at "$2:7000" --json --data "$1.data" >invite.json
  sed -n 's/.*"link": *"\([^"]*\)".*/\1/p' invite.json >"$3.link"
  test -s "$3.link"
}
copy() {
  timeout 180 ip netns exec "h$1" ./ferry copy "$(cat "$2.link")" "$2.got" --keep-free 0 --data "$2.data" >"$2.log" 2>&1
}
outside sam 200
for i in $homes; do home "$i"; done
echo "$n homes behind separate routers, 20 ms and 100 Mbit/s outbound"
share sam 203.0.113.200 Chapter.cbz
for i in $homes; do invite sam 203.0.113.200 "$i"; done
unzip -p Chapter.cbz '*.png' >pages
test "$(wc -c <pages)" -eq 4194304
for i in $homes; do
  copy "$i" "$i" &
  echo "$!" >"$i.pid"
done
good=0
for i in $homes; do
  if ! wait "$(cat "$i.pid")"; then echo "Home $i failed to copy" >&2; continue; fi
  file=$(find "$i.got" -name '*.cbz')
  unzip -p "$file" '*.png' >received
  cmp pages received
  if [ "$good" = 0 ]; then first=$file; else cmp "$first" "$file"; fi
  good=$((good + 1))
done
echo "$good of $n copied all 4 MiB with identical archives"
test "$good" = "$n"

# Leave one MiB for a four MiB chapter on a disposable filesystem.
# Never fill the container's own disk, even if the mount failed.
mkdir tight.got
mount -t tmpfs -o size=32m tmpfs tight.got
dd if=/dev/zero of=tight.got/.reserved bs=1048576 count=31 2>/dev/null
invite sam 203.0.113.200 tight
status=0
copy 3 tight || status=$?
test "$status" = 2
grep -q 'Ferry always leaves' tight.log
test -z "$(find tight.got -name '*.cbz')"
rm tight.got/.reserved
copy 3 tight
cmp "$first" "$(find tight.got -name '*.cbz')"
umount tight.got
echo "A full disk left no partial chapter. The same invitation worked after making room"

# The same invitation must work once the router lets the neighbour in.
share h2 192.168.1.2 "$first"
invite h2 203.0.113.2 neighbour
status=0
copy 3 neighbour || status=$?
test "$status" = 2
test -z "$(find neighbour.got -name '*.cbz' 2>/dev/null || true)"
ip netns exec r2 iptables -t nat -A PREROUTING -i wan -p tcp --dport 7000 -j DNAT --to-destination 192.168.1.2:7000
ip netns exec r2 iptables -I FORWARD -i wan -p tcp --dport 7000 -j ACCEPT
copy 3 neighbour
cmp "$first" "$(find neighbour.got -name '*.cbz')"
echo "The neighbour could copy only after port forwarding"

if [ "${2:-0}" -gt 0 ]; then
  outage=$2
  . ./outage.sh
fi
