# Two homes, each behind a router

One Linux container with no network of its own. Inside it are two homes with the same private address, a router for each, a third
home whose router is behind another one, and a helper. They run the real program, and share and copy a generated 4 MiB chapter.

```sh
target=x86_64-unknown-linux-musl
ferry/linux.sh "$target"
research/homes/run.sh "target/$target/release/ferry"
```

It needs Docker and Node, takes about 40 seconds, and is stopped after four minutes. GitHub runs it for every change.
[homes.sh](homes.sh) checks that

- another home can’t copy until the owner turns it on
- when the router won’t open a way in, Ferry says so, and refuses to make a link
- NAT-PMP alone and UPnP alone each open a way in, and the copy has every page
- turning it off takes the way in off the router
- behind a second router, Ferry doesn’t say that it worked
- through a helper, that home can be copied from
- everything the helper saw holds no file name, invitation or page

**The routers are Linux, and [miniupnpd](https://miniupnp.tuxfamily.org) opens the way in.** Many real routers run the same program, and many
don’t. This can’t show how others behave, what an internet company blocks, whether a link still works after a home’s address
changes, or what a phone or a Mac asks before it lets Ferry use the network. Those need two real homes.
