# Measurements and models

| File | What it asks | Runs on |
|---|---|---|
| [`proofs/`](proofs) | Can copying, repair and syncing go wrong, in any order? | Models in TLA+ and Lean |
| [`carry.mjs`](carry.mjs) | Who replaces a missing copy when nobody’s in charge? | A pretend network |
| [`shards.mjs`](shards.mjs) | Do any 4 of 12 pieces rebuild a page, and how much safer is that than three copies? | Real arithmetic, made-up losses |
| [Redundant storage](redundancy.md) | When can six providers restore a chapter after four failures? | TLA+ and a separate [decoder experiment](shards-providers.md) |
| [`near-ferry-test.py`](near-ferry-test.py) | If ferries passed things on for strangers, how often could somebody watching work out what you read? | A pretend network. [See below](#passing-things-on-for-strangers) |
| [Server pages](server-pages.md) | Does streaming a page change reading progress? | Local Komga and Kavita servers and an iPhone simulator with a test catalogue |
| [`search.py`](search.py) | Does the real program find a name that was typed badly? | The real program, made-up titles |
| [`metal/`](metal) | What can Linux do for storing, checking and sending pages? | Linux, in a virtual machine on one Mac |
| [`pictures/`](pictures) | Which picture format is smallest when it looks the same? | Real pages from a free comic |

## Passing things on for strangers

**This is about something that isn’t built.** Today a ferry only answers people it invited, or anybody if its shelf is public. [Privacy](../docs/privacy.md) has both, kept apart.

[`near-ferry-test.py`](near-ferry-test.py) compares ways of getting a chapter from a stranger’s home through other ferries, so that nobody on the way knows both who you are and what you’re reading. [`near-ferry-test.results.txt`](near-ferry-test.results.txt) is what it printed.

| What | In this test |
|---|---|
| Homes | 4,000, made up |
| Time | Three years, ten chapters a month, average of four runs |
| Somebody watching | Runs 30 ferries, about 1 in 20 of those that pass things on. They’re always on, and can always match what two of them saw |
| Rates | Made up: who sleeps when, who leaves, who can be reached, who says yes to helping |
| The real core | **Not used.** It’s arithmetic about who is next to whom |

**What the words mean**

- **Caught:** at least once in three years, the ferry next to you was theirs, and so was the one at the far end. They know your address and the chapter.
- **Narrowed:** they know the chapter, and that you’re one of a few homes.
- **Waits:** the chapter can’t start because either relay stage lacks an available helper.
- **Fast** and **private** are the two settings. “Private” is now called “Friends only”.

**What it can’t tell you**

- How fast anything downloads. It counts waiting and sending, not speed.
- What a publisher’s own dock sees. On Fast you’d go straight to it, and it sees you.
- That “friends only” is safe. Its 0% follows from what “caught” means: only a stranger’s ferry next to you can catch you, and there isn’t one. Friends still see when you fetch and how much.
- What a real network would do. With 100 homes instead of 4,000, six watching ferries caught nearly half of all readers.

```sh
python3 -m venv /tmp/near && /tmp/near/bin/pip install numpy
/tmp/near/bin/python research/near-ferry-test.py | diff research/near-ferry-test.results.txt -
```

It takes a minute or two. Run again on 25 December 2026 with Python 3.14.6 and numpy 2.5.5, it printed exactly the saved results.

**Still to read in full.** We’ve only seen summaries of these, so [the paper](../paper/last-ferry.pdf) doesn’t cite them yet:

- [Tor’s shared random value](https://spec.torproject.org/rend-spec/shared-random.html) and [Trawling for Tor Hidden Services](https://orbilu.uni.lu/handle/10993/17181)
- One Fast Guard for Life, and [Guard Sets](https://www.petsymposium.org/popets/2015/popets-2015-0017.php)
- [OneSwarm](https://homes.cs.washington.edu/~arvind/papers/oneswarm.pdf), and [the attack on it](https://people.cs.umass.edu/~liberato/home/publication/forensic-investigation-of-the-oneswarm)
- [Spotting downloaders in Freenet](https://people.cs.umass.edu/~liberato/home/publication/statistical-detection-of-downloaders-in-freenet), and [Freenet’s reply](https://www.hyphanet.org/the-discredited-levine-2017-approach-is-still-used.html)
- [Tribler](https://arxiv.org/abs/1507.00245)
- [Hiding files on IPFS](https://arxiv.org/abs/2307.12212)
- [Erasure coding or copies](https://pmg.csail.mit.edu/pubs/IPTPS05-abstract.html)
- [The Anonymity Trilemma](https://eprint.iacr.org/2017/954)
- [Popcorn](https://www.usenix.org/conference/nsdi16/technical-sessions/presentation/gupta-trinabh)

[Distribution](proofs/Distribution.tla) models one edition on three hosts. Two hosts
must have it online before publication. One host can then go offline while a
copy remains available. Withdrawal takes effect locally when notice arrives.
An uninformed host can still share, and a private copy can remain. The model
checks all 368 reachable states. [The negative control](proofs/Distribution2.cfg)
forgets withdrawals and lets a delayed listing restore an offer. These are
protocol rules. The model assumes intact storage and does not test a deployed service.
