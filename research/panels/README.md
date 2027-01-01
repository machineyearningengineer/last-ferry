# Finding the panels

[`core/panels`](../../core/panels/src/lib.rs) finds the panels on a page and puts them in reading order. This is how we scored it. All the numbers are in [results.txt](results.txt).

**How it works.** It shrinks the page and works out the colour of the paper. It cuts the page along the clearest gap, then cuts each part again, until no gaps are left. Where gaps lean, it follows the paper round each panel instead. Then it says how sure it is. Under 0.5, the reader shows the whole page.

## On pages drawn from numbers

We draw the pages, so we know where every panel is. There are 19 kinds, and no one else’s art. It was tuned on 40 of each. The scores come from 60 others of each, which weren’t used for tuning.

| On the 1,140 pages kept aside | Ferry, when it’s sure | Apple’s rectangle finder |
|---|---|---|
| Of what it found, how much was a panel | 99.2% | 73.2% |
| Of the panels there, how many it found | 85.1% | 60.1% |
| Pages with every panel right, or rightly shown whole | 77.5% | 38.5% |
| When it found every panel, how often the order was right | 100% | 98.0% |
| Pages that would show the reader something wrong | 117 | 707 |

A panel counts as found when it and the real one share at least half of the area they cover together. “Close” in the results asks for 80%. Apple’s finder only finds rectangles, so the order is ours in both columns.

Of the 117 wrong pages, 60 are small panels set inside bigger ones, which it never finds. [Where it goes wrong](../../docs/readers.md#one-panel-at-a-time) has the rest.

## On real pages

Our pages are tidier than real ones, so these numbers say more about what it can’t do than how often it’ll work. We also looked at [Pepper&Carrot](https://www.peppercarrot.com) by David Revoy, which is [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). The pages aren’t in this repository, and an AI agent judged them by eye, so nobody has checked that count.

| Pages | Went by panels | All right | Wrong | Shown whole |
|---|---|---|---|---|
| 32 we looked at while tuning | 27 | 23 | 4 | 5 |
| 18 we hadn’t seen | 15 | 14 | 1 | 3 |

Every wrong one joined panels together. The order was right each time. **We haven’t tried it on a real page that reads right to left.**

## Run it

```sh
cargo run --release -p ferry-panels --example panels             # the scores
cargo run --release -p ferry-panels --example panels -- time     # how long a page takes
cargo run --release -p ferry-panels --example panels -- save DIR # the pages, to look at
```

Put `sure` in place of `time` to see what each way of saying “sure enough” would cost. Apple’s side needs a Mac, and the pages from `save`:

```sh
swiftc -O research/panels/mac.swift -o /tmp/panels-mac
/tmp/panels-mac vision DIR > /tmp/vision.txt
cargo run --release -p ferry-panels --example panels -- compare /tmp/vision.txt
/tmp/panels-mac draw OUT.png 6 620 DIR/Grid-1000.pgm DIR/Inset-1000.pgm   # what was found, numbered
```
