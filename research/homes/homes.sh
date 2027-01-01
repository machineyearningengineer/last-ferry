#!/bin/sh
# Only run inside the disposable container made by run.sh.
#
# Sam shares from behind one router. Pat copies from behind another. Lee's router is behind a second one, like a home whose
# internet company shares one address between many. Every router here is Linux with the same rules a home router has, and the
# one that opens a way in is miniupnpd, which many real ones run. It won't work with addresses kept for documents, so these look
# like the internet's. Nothing leaves the container.
set -eu
cd /homes
# wire NAME LINK IP/SIZE GATEWAY: puts somebody on a switch.
wire() {
  ip link add "$2-$1" type veth peer name "$5" netns "$1"
  ip link set "$2-$1" master "$2" up
  ip -n "$1" addr add "$3" dev "$5"
  ip -n "$1" link set "$5" up
  if [ -n "$4" ]; then ip -n "$1" route add default via "$4"; fi
}
switch() { ip link add "$1" type bridge; ip link set "$1" up; }
place() { ip netns add "$1"; ip -n "$1" link set lo up; }
# A router lets out whoever asks from inside, and drops whoever calls.
router() {
  place "$1"
  wire "$1" "$2" "$3" "$4" wan
  wire "$1" "$5" "$6" "" lan
  ip netns exec "$1" sh -ec 'mount -t proc proc /proc; echo 1 >/proc/sys/net/ipv4/ip_forward'
  ip netns exec "$1" nft -f - <<'RULES'
table inet filter {
  chain asked {}
  chain forward {
    type filter hook forward priority 0; policy drop;
    ct state established,related accept
    iifname "lan" accept
    jump asked
  }
}
table inet nat {
  chain asked {}
  chain leaving {}
  chain prerouting { type nat hook prerouting priority -100; iifname "wan" jump asked; }
  chain postrouting { type nat hook postrouting priority 100; oifname "wan" masquerade; }
}
RULES
}
# opens ROUTER PMP UPNP: a router that can be asked for a way in.
opens() {
  printf '%s\n' ext_ifname=wan listening_ip=lan port=5000 "enable_natpmp=$2" "enable_upnp=$3" secure_mode=yes \
    system_uptime=yes upnp_table_name=filter upnp_nat_table_name=nat upnp_forward_chain=asked \
    upnp_nat_chain=asked upnp_nat_postrouting_chain=leaving uuid=00000000-0000-0000-0000-000000000000 "allow 1024-65535 0.0.0.0/0 1024-65535" \
    "deny 0-65535 0.0.0.0/0 0-65535" >"$1.conf"
  ip netns exec "$1" miniupnpd -d -f "$PWD/$1.conf" -P "$PWD/$1.run" >"$1.log" 2>&1 &
  echo "$!" >"$1.pid"
  sleep 1
}
shuts() { kill "$(cat "$1.pid")"; wait "$(cat "$1.pid")" 2>/dev/null || true; rm -f "$1.run"; }
ok() { echo "ok   $*"; }
fail() { echo "FAIL $*" >&2; tail -n 20 ./*.log >&2; exit 1; }
at() { who=$1; shift; ip netns exec "$who" "$@"; }
ferry() { who=$1; shift; at "$who" ./ferry "$@" --data "$who.data"; }
# until_now WHO WORD: waits for what it says about other homes.
until_now() {
  for _ in $(seq 80); do
    ferry "$1" guests "$1" --json >"$1.now"
    if grep -Eq "\"now\": *\"($2)\"" "$1.now"; then return; fi
    sleep 0.5
  done
  cat "$1.now" >&2
  fail "$1 never said $2"
}
invite() { ferry "$1" invite "$2" "$1" --json >invite.json && sed -n 's/.*"link": *"\([^"]*\)".*/\1/p' invite.json >"$2.link" && test -s "$2.link"; }
copies() {
  rm -rf pat.got pat.data
  timeout 40 ip netns exec pat ./ferry copy "$(cat "$1.link")" pat.got --keep-free 0 --data pat.data >pat.log 2>&1 || return 1
  unzip -p "$(find pat.got -name '*.cbz')" '*.png' | cmp - pages
}
share() {
  mkdir "$1"; cp Chapter.cbz "$1/"
  at "$1" ./ferry share "$1" --port 7077 --network --data "$1.data" >"$1.log" 2>&1 &
  for _ in $(seq 100); do if at "$1" nc -z 127.0.0.1 7077 2>/dev/null; then return; fi; sleep 0.1; done
  fail "$1 didn't start"
}

switch net; switch sams; switch pats; switch lees; switch isp
router r-sam net 11.0.0.2/24 "" sams 192.168.1.1/24
router r-pat net 11.0.0.3/24 "" pats 192.168.1.1/24
router r-isp net 11.0.0.4/24 "" isp 100.64.0.1/10
router r-lee isp 100.64.0.2/10 100.64.0.1 lees 192.168.1.1/24
for home in sam pat lee; do place "$home"; wire "$home" "${home}s" 192.168.1.2/24 192.168.1.1 eth0; done
place helper; wire helper net 11.0.0.9/24 "" eth0
unzip -p Chapter.cbz '*.png' >pages
at pat ping -c1 -W2 11.0.0.9 >/dev/null || fail "pat has no way out"
if at helper ping -c1 -W1 192.168.1.2 >/dev/null 2>&1; then fail "the routers let anybody in"; fi

share sam
invite sam early
if copies early; then fail "pat copied with no way in"; fi
ok "with nothing turned on, another home can't copy"
ferry sam outside sam >sam.says
until_now sam shut
grep -q 'ferry helper' sam.now || fail "it doesn't say what to do"
if invite sam nowhere 2>no; then fail "it made a link that leads nowhere"; fi
ok "a router that won't open a way in is said plainly, and nobody is sent a link that leads nowhere"

# pmp, then upnp, so each is used at least once.
for way in "yes no NAT-PMP" "no yes UPnP"; do
  # shellcheck disable=SC2086
  set -- $way
  opens r-sam "$1" "$2"
  ferry sam outside sam --off >/dev/null; until_now sam off; sleep 3
  ferry sam outside sam >/dev/null; until_now sam router
  invite sam "by-$3"
  grep -q '//11.0.0.2:' "by-$3.link" || fail "the link isn't to the router"
  copies "by-$3" || fail "pat couldn't copy through $3"
  ok "$3 opens a way in, and the other home copies every page"
  if at pat nc -z -w 2 11.0.0.2 7077; then fail "the usual port is open too"; fi
  ferry sam outside sam --off >/dev/null; until_now sam off; sleep 4
  if copies "by-$3"; then fail "turning it off left it open"; fi
  if at r-sam nft list chain inet nat asked | grep -q dnat; then fail "the router still has the way in"; fi
  ok "turning it off takes it away from the router"
  shuts r-sam
done

share lee
opens r-lee yes yes
ferry lee outside lee >/dev/null
# This router won't say where it is when that's not on the internet. Others do, and then it's second.
until_now lee "shut|second"
ok "behind a second router, it doesn't say it worked"
at helper ./ferry helper --port 7070 --homes 4 --at 11.0.0.9 --data helper.data >helper.log 2>&1 &
for _ in $(seq 50); do if grep -q 'ferry://' helper.log; then break; fi; sleep 0.1; done
link=$(sed -n "s/.*\(ferry:[^']*\).*/\1/p" helper.log | head -1)
at helper tcpdump -i eth0 -s 0 -U -w "$PWD/seen.pcap" >/dev/null 2>&1 &
tap=$!
ferry lee outside lee --helper "$link" >/dev/null
until_now lee helper
invite lee through
grep -q '//11.0.0.9:' through.link || fail "the link isn't to the helper"
copies through || fail "pat couldn't copy through the helper"
ok "through a helper, a home behind two routers can be copied from"
sleep 1; kill "$tap"; wait "$tap" 2>/dev/null || true
test "$(wc -c <seen.pcap)" -gt 8000000 || fail "the helper's traffic wasn't all written down"
secret=$(sed -n 's/.*=\([0-9a-f]*\)#.*/\1/p' through.link); test -n "$secret"
dd if=pages bs=1 skip=100000 count=24 2>/dev/null >piece
for words in Chapter.cbz "$secret" "$(echo "$link" | sed -n 's/.*=\([0-9a-f]*\)#.*/\1/p')"; do
  if grep -aqF "$words" seen.pcap; then fail "the helper saw $words"; fi
done
# The same search finds the page where it really is, so finding nothing means something.
hex() { od -An -v -tx1 "$1" | tr -d ' \n'; }
hex pages | grep -qF "$(hex piece)" || fail "the search for a page doesn't work"
if hex seen.pcap | grep -qF "$(hex piece)"; then fail "the helper saw a page"; fi
ok "the helper passed on every byte and saw no name, invitation or page"
echo "Two homes behind routers can share"
