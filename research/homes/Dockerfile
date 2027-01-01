FROM ubuntu:24.04
RUN apt-get update -qq && DEBIAN_FRONTEND=noninteractive apt-get install -y -qq --no-install-recommends \
  iproute2 iputils-ping miniupnpd-nftables netcat-openbsd nftables tcpdump unzip >/dev/null 2>&1 && rm -rf /var/lib/apt/lists
