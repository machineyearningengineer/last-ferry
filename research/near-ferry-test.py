"""Which ferry sits next to you, which comes second, and who passes things on. Second version, after three reviewers.
A pretend network with made-up numbers, not the real core. The monitor can always match two of its own ferries.
Path: reader > near > second > far > carrier's near > carrier. `tail` is how many ferries stand on the carrier's side: 2, 1, or 0.
With tail 0 the second one is the carrier's own, so it's a new one for each piece, and the near ferry can work out the comic by itself.
Homes sleep at night, in three time zones. Friends and strangers leave. The second ferry can be asleep too.
caught:   ever, in three years: the near ferry is the monitor's, and it saw two pieces of one chapter at the far end.
seen:     the share of all chapters caught like that.
narrowed: ever: the second ferry is the monitor's. It has the near ferry's address and the comic. `among` counts homes using it in a three-day round, not at once.
waits:    chapters that cannot start because either relay stage lacks an available helper.
Needs numpy. About a minute on 6 cores."""
import numpy as np
from multiprocessing import Pool
MONTHS, CHAPTERS, PIECES, MB = 36, 10, 40, 15
REACH, STEADY, QUIT = .6, .4, .03       # can be reached; always on; leave each month
BASE = dict(homes=4000, near='friend first', yes=.25, fyes=.5, monitors=30, friends=4, n1=3, n2=3, second=0, asleep='stranger', keys=True, tail=2, ahead=0)

def run(a):
    seed, o = a; o = {**BASE, **o}; H, M = o['homes'], o['monitors']; r = np.random.default_rng(seed); T = H + M
    zone = r.choice([0, 8, 16], H, p=[.4, .3, .3]); reach = r.random(H) < REACH; listed = reach & (r.random(H) < o['yes'])
    if o.get('fixed_share'):
        M = round(listed.sum() / 19)  # one watcher per 19 listed homes, to the nearest whole ferry
        T = H + M
    if o.get('limits'):
        # Independent streams leave the baseline choices of neighbours and hours unchanged.
        dates = np.random.default_rng([seed, 1])
        compromised = np.random.default_rng([seed, 2]).random(T) < o.get('hostile_friends', 0)
        solo = hits = 0
    helps = reach & (listed | (r.random(H) < o['fyes'])); steady = np.append(r.random(H) < STEADY, np.ones(M, bool)); z = np.append(zone, np.zeros(M, int))
    pub = np.append(np.flatnonzero(listed), np.arange(H, T)); p = M / len(pub); q = 1. if o['keys'] else 1 - (1 - p) ** 2
    new = lambda shape: r.choice(pub, shape)
    near, two = np.full((H, o['n1']), -1), new((H, o['n2'])); isf = np.zeros(near.shape, bool)
    if o['near'].startswith('friend'):                          # four friends in five live in your time zone
        by = [np.flatnonzero(zone == k) for k in (0, 8, 16)]
        for h in range(H):
            k = r.poisson(o['friends']); f = np.where(r.random(k) < .8, r.choice(by[zone[h] // 8], k), r.integers(0, H, k))
            f = f[helps[f] & (f != h)][:o['n1']]; near[h, :len(f)] = f; isf[h, :len(f)] = True
    agreed = isf.any(1)
    if o['near'] != 'friend only': near = np.where(near < 0, new(near.shape), near)
    caught, narrowed = np.zeros(H, bool), np.zeros(H, bool); among = []; load = np.zeros(T); waits = seen = byf = 0; me = np.arange(H)
    awake = lambda who, hour: (who >= 0) & (steady[who] | ((hour[:, None] - z[who] - 16) % 24 < 8))
    for m in range(MONTHS):
        go = (near >= 0) & (near < H) & (r.random(near.shape) < QUIT)                 # whoever leaves is replaced by a stranger
        near = np.where(go, new(near.shape) if o['near'] != 'friend only' else -1, near); isf &= ~go; agreed = isf.any(1)
        go = (two < H) & (r.random(two.shape) < QUIT)
        if o['second'] and m % o['second'] == 0: go[:] = True
        two = np.where(go, new(two.shape), two)
        for _ in range(CHAPTERS):
            hour = (zone + 17 + r.integers(0, 7, H)) % 24
            if o['ahead']:                                       # fetched before it's wanted: take the first hour that works
                done = np.zeros(H, bool)
                for j in range(o['ahead']):                      # 8 is your own evening only, 24 is a home computer left on
                    t = (zone + 16 + j) % 24; u = awake(near, t)
                    if o['asleep'] == 'wait': u &= isf | ~agreed[:, None]
                    now = ~done & u.any(1) & awake(two, t).any(1); hour = np.where(now, t, hour); done |= now
            if o['near'] == 'new each time': up1 = np.ones((H, 1), bool); x = new(H); i = np.zeros(H, int); bad = r.binomial(PIECES, p * q, H) >= 2
            else:
                up1 = awake(near, hour)
                if o['asleep'] == 'wait': up1 &= isf | ~agreed[:, None]
                i = up1.argmax(1); x = near[me, i]
                far = r.binomial(PIECES, q, H) >= 2
                bad = (x >= H) & far
                if o.get('limits'):
                    # A compromised helper reports only when used as a friend.
                    bad |= isf[me, i] & compromised[x] & far
            if o['second'] == -1: up2 = np.ones((H, 1), bool); spy = r.binomial(PIECES, p * q, H) >= 2
            else: up2 = awake(two, hour); s = two[me, up2.argmax(1)]; spy = (s >= H) & (r.binomial(PIECES, q, H) >= 2)
            ok = up1.any(1) & up2.any(1); waits += (~ok).sum(); bad &= ok; caught |= bad; seen += bad.sum()
            if o['near'] != 'new each time':
                byf += (isf[me, i] & ok).sum(); hit = ok & ~bad & (x < H) & spy; narrowed |= hit
                if o.get('limits'):
                    # Spread one chapter round across three days. Count other homes using the same
                    # neighbour in the same clock hour, conditional on the second ferry seeing the request.
                    bucket = x * 72 + dates.integers(0, 3, H) * 24 + hour
                    active = np.sort(bucket[ok])
                    size = np.searchsorted(active, bucket[hit], 'right') - np.searchsorted(active, bucket[hit])
                    assert np.all(size >= 1)
                    hits += len(size); solo += (size == 1).sum()
                else:
                    among.append(np.bincount(x[ok], minlength=T)[x[hit]])
            np.add.at(load, x[ok], PIECES)
            if o['second'] != -1: np.add.at(load, s[ok], PIECES)
    n = H * MONTHS * CHAPTERS
    if o['second'] == -1:
        # Draw once for all delivered pieces. Each one independently picks a public ferry.
        load[pub] += r.multinomial((n - waits) * PIECES, np.full(len(pub), 1 / len(pub)))
    load[pub] += (n - waits) * PIECES * o['tail'] / len(pub); g = np.concatenate(among) if among else np.array([])
    if o.get('limits'):
        return p, H, n, caught.sum(), seen, hits, solo
    gb = load[pub[pub < H]] * MB / PIECES / 1000 / MONTHS
    return p, caught.mean(), seen / n, narrowed.mean() if o['near'] != 'new each time' else np.nan, np.median(g) if len(g) else np.nan, waits / n, byf / max(n - waits, 1), np.median(gb), np.quantile(gb, .99)

def rows(key, values, **more): return [(f'{key} {v}', {key: v, **more}) for v in values]
NEAR = ('new each time', 'stranger', 'friend first', 'friend only')
G = [('A. Next to you', rows('near', NEAR)),
 ('B. Second: -1 new for each piece, 1 or 6 months, 0 until it leaves', rows('second', (-1, 1, 6, 0))),
 ('C. How many you keep: near and second', [(f'{a} near, {b} second', dict(n1=a, n2=b)) for a in (1, 2, 3) for b in (2, 3)]),
 ('D. When every friend is asleep', [(f'{w}, {f} friends', dict(asleep=w, friends=f)) for f in (2, 4, 8) for w in ('stranger', 'wait')]),
 ('E. Share of homes that pass things on for strangers. The monitor has 30 ferries', rows('yes', (.05, .1, .25, .5, .9))),
 ('F. The same, but the monitor keeps up: always 1 in 20', [(f'yes {y}', dict(yes=y, monitors=round(4000 * REACH * y / 19))) for y in (.05, .1, .25, .5, .9)]),
 ('G. Share of friends who help friends', rows('fyes', (0, .25, .5, 1))),
 ('H. Homes in the network. The monitor has 6 ferries', rows('homes', (100, 300, 1000, 4000), monitors=6)),
 ('I. If carrier keys can\'t be made to order', [(f'{n}', dict(near=n, keys=False)) for n in NEAR[:3]]),
 ('J. Ferries between the two homes', [('2', dict(second=-1, tail=0)), ('3', dict(tail=1)), ('4', dict(tail=2))]),
 ('K. The two settings', [('fast', dict(tail=1)), ('fast, 90% pass on', dict(tail=1, yes=.9)), ('private: friends only', dict(near='friend only', tail=2)),
  ('private, 8 friends', dict(near='friend only', tail=2, friends=8))]),
 ('L. Fetched ahead: 8 is your own evening, 24 is a computer left on', [(f'{n}, {f} friends, {a}h', dict(tail=t, near=w, friends=f, ahead=a)) for n, w, t in (('fast', 'friend first', 1), ('private', 'friend only', 2)) for f in (4, 8) for a in (0, 8, 24)]),
 ('M. Fast, 4 friends, waits for a sleeping friend', [(f'{a}h ahead', dict(tail=1, asleep='wait', ahead=a)) for a in (0, 8, 24)])]
def limits():
    cases = [
        ('Fast', dict(tail=1)),
        ('Friends only', dict(near='friend only')),
        ('Friends only, 5% hostile', dict(near='friend only', hostile_friends=.05)),
        *((f'Fast, {h} homes', dict(homes=h, fixed_share=True, tail=1)) for h in (300, 1000, 4000, 12000)),
    ]
    print('Synthetic relay paths, four seeds (0 to 3), 360 planned chapters per home. No traffic or page sizes.')
    print('Final four rows target 5% watching relays, rounded to whole ferries. Other rows use 30 watchers.')
    print('Case                       watching   caught    seen  severity   alone    hits')
    for name, opts in cases:
        rows = [run((seed, dict(limits=True, **opts))) for seed in range(4)]
        share, homes, chapters, caught, seen, hits, solo = np.sum(rows, axis=0)
        assert 0 <= caught <= homes and caught <= seen <= caught * MONTHS * CHAPTERS
        assert 0 <= solo <= hits <= chapters
        severity = f'{seen / (caught * MONTHS * CHAPTERS):.1%}' if caught else 'n/a'
        alone = f'{solo / hits:.1%}' if hits else 'n/a'
        print(f'{name:26} {share / len(rows):8.1%} {caught / homes:8.1%} {seen / chapters:7.1%} {severity:>9} {alone:>7} {int(hits):7}')

if __name__ == '__main__':
    import sys
    if sys.argv[1:] == ['--limits']:
        limits()
        sys.exit(0)
    print('4000 homes, 36 months, 10 chapters a month, average of 4 runs. Unless it says otherwise: friend first, 3 near and 3 second,\n25% pass on for strangers, 50% of the rest help friends, the monitor has 30 ferries and can make carrier keys to order.')
    jobs = [(s, o) for _, g in G for _, o in g for s in range(4)]
    with Pool(6) as pool: out = iter(pool.map(run, jobs, chunksize=1))
    for t, g in G:
        print(f"\n{t}\n{'':28}{'monitor':>8}{'caught':>8}{'seen':>7}{'narrowed':>9}{'among':>6}{'waits':>7}{'friend':>7}{'GB/mo':>7}{'busy':>6}")
        for name, _ in g:
            v = np.array([next(out) for _ in range(4)]); c = [np.nanmean(k) if not np.isnan(k).all() else np.nan for k in v.T]
            print(f'{name:28}{c[0]:8.1%}{c[1]:8.1%}{c[2]:7.1%}{c[3]:9.1%}{c[4]:6.0f}{c[5]:7.1%}{c[6]:7.0%}{c[7]:7.1f}{c[8]:6.0f}')
    r = np.random.default_rng(1); print(f"\nA monitor holding 10 of a chapter's 120 pieces sees two or more of the 40 a reader asks for {np.mean(r.hypergeometric(10, 110, 40, 10**6) >= 2):.0%} of the time")
