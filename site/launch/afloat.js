// How a ferry moves when something disturbs it. Both seas on the launch page use this.
const float = () => ({ x: 0, y: 0, vx: 0, vy: 0, tilt: 0, tv: 0, hop: 0 })
/** Push a ferry. It slides, rocks and comes back. */
const shove = (a, dx, dy, power) => { const d = Math.hypot(dx, dy) || 1; a.vx += dx / d * power; a.vy += dy / d * power * .4; a.tv += dx / d * power * .022 }
/** Move it on by dt seconds, towards where it wants to be. */
const settle = (a, dt, x = 0, y = 0) => { a.vx += ((x - a.x) * .3 - a.vx * .8) * dt; a.vy += ((y - a.y) * .5 - a.vy * .9) * dt; a.x += a.vx * dt; a.y += a.vy * dt; a.tv += (-a.tilt * 34 - a.tv * 2.4) * dt; a.tilt = Math.max(-.32, Math.min(.32, a.tilt + a.tv * dt)); a.hop = Math.max(0, a.hop - dt * 1.7) }
/** A ring is [across, down, age, strength]. This shoves the ferry at the moment the ring's edge reaches it. */
const reach = (ring, a, x, y, size, dt) => { const [rx, ry, age, power] = ring, dx = x - rx, dy = y - ry, d = Math.hypot(dx, dy * 2.6), edge = z => (14 + z / 2.6 * 190) * power; if (age < 2.6 && d > 20 && d > edge(age - dt) && d <= edge(age)) shove(a, dx, dy, 70 * power * (1 - age / 2.6) / Math.sqrt(size)) }
