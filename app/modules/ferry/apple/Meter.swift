import Foundation

/// How long there's been a page in front of you. It's only sums: it has no clock of its own, and it keeps nothing.
///
/// The time between two signs of you counts once the second one comes. Turning a page is a sign, and so are scrolling, opening
/// a chapter and leaving it. If the second one takes too long you'd walked away, and none of that time counts.
struct Meter {
  /// Time in one chapter, in one hour of one day where you are.
  struct Time: Equatable { var release: String, day: String, hour: Int, seconds: Int, done: Bool }
  private struct Spot: Hashable { var release: String, day: String, hour: Int }

  /// A slow page with a lot on it takes minutes. Longer than this, and nobody can tell whether you were there.
  static let longest = 600.0
  /// It's written down about this often, so a crash loses little.
  static let enough = 60.0

  /// A calendar keeps the time zone it was made in, and you might land in another one with Ferry still open.
  var calendar = {
    var here = Calendar(identifier: .gregorian)
    here.timeZone = .autoupdatingCurrent
    return here
  }()
  private var release = "", front = false
  private var since: Double?
  private var held: [Spot: Double] = [:], done: Set<Spot> = []

  /// Another chapter is the one you're reading, or none is. `now` only ever goes forward, whatever somebody sets the clock to.
  mutating func open(_ next: String, now: Double, wall: Date) {
    guard next != release else { return }
    sign(now: now, wall: wall)
    release = next
    since = front && release != "" ? now : nil
  }
  mutating func sign(now: Double, wall: Date) {
    guard let from = since else { return }
    since = now
    count(now - from, until: wall)
  }
  /// Whether anybody can see it. `sure` says that somebody was there until now, and it didn't just go dark.
  mutating func show(_ yes: Bool, sure: Bool, now: Double, wall: Date) {
    guard yes != front else { return }
    if sure { sign(now: now, wall: wall) }
    front = yes
    since = front && release != "" ? now : nil
  }
  mutating func finish(_ which: String, wall: Date) {
    guard front, which != "" else { return }
    done.insert(spot(which, wall))
  }
  /// What to write down: whole seconds, and the rest waits. `all` when you've stopped.
  mutating func take(all: Bool) -> [Time] {
    guard all || !done.isEmpty || held.values.reduce(0, +) >= Self.enough else { return [] }
    let spots = Set(held.filter { $0.value >= 1 }.keys).union(done)
    let times = spots.map { Time(release: $0.release, day: $0.day, hour: $0.hour, seconds: min(3600, Int(held[$0] ?? 0)), done: done.contains($0)) }
    for time in times { held[Spot(release: time.release, day: time.day, hour: time.hour), default: 0] -= Double(time.seconds) }
    held = all ? [:] : held.filter { $0.value > 0 }
    done = []
    return times.sorted { ($0.day, $0.hour, $0.release) < ($1.day, $1.hour, $1.release) }
  }

  /// At five past the hour, eight minutes are five in this one and three in the one before.
  private mutating func count(_ gap: Double, until wall: Date) {
    guard gap > 0, gap <= Self.longest else { return }
    var (left, end) = (gap, wall)
    while left > 0 {
      // Just before it, because the very start of an hour belongs to the one before when counting back.
      let start = calendar.dateInterval(of: .hour, for: end.addingTimeInterval(-0.001))?.start ?? end.addingTimeInterval(-left)
      let part = min(left, end.timeIntervalSince(start))
      held[spot(release, end.addingTimeInterval(-part / 2)), default: 0] += part
      (left, end) = (left - part, end.addingTimeInterval(-part))
    }
  }
  private func spot(_ release: String, _ when: Date) -> Spot {
    Spot(release: release, day: day(when), hour: calendar.component(.hour, from: when))
  }
  func day(_ when: Date) -> String {
    let d = calendar.dateComponents([.year, .month, .day], from: when)
    return String(format: "%04d-%02d-%02d", d.year ?? 0, d.month ?? 0, d.day ?? 0)
  }
}
