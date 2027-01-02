import Foundation

/// A clock that only moves when it's told to, and a wall clock beside it that somebody can set.
struct Desk {
  var meter = Meter(), now = 1000.0, wall: Date
  init(_ zone: String, _ when: String) {
    meter.calendar.timeZone = TimeZone(identifier: zone)!
    wall = ISO8601DateFormatter().date(from: when)!
  }
  mutating func wait(_ seconds: Double) { now += seconds; wall += seconds }
  mutating func open(_ release: String) { meter.open(release, now: now, wall: wall) }
  mutating func turn() { meter.sign(now: now, wall: wall) }
  mutating func show(_ yes: Bool, sure: Bool = true) { meter.show(yes, sure: sure, now: now, wall: wall) }
  mutating func read(_ release: String, pages: Int, each: Double) {
    open(release)
    for _ in 0..<pages { wait(each); turn() }
  }
  mutating func told() -> [Meter.Time] { meter.take(all: true) }
  mutating func seconds() -> Int { told().reduce(0) { $0 + $1.seconds } }
}

@main struct CheckMeter {
  static func main() {
    func same<T: Equatable>(_ a: T, _ b: T, _ why: String) { precondition(a == b, "\(why): \(a), not \(b)") }

    var desk = Desk("Europe/London", "2026-03-10T09:10:00Z")
    desk.read("a", pages: 10, each: 30)
    same(desk.seconds(), 0, "Nobody could see it")
    desk.show(true)
    for _ in 0..<10 { desk.wait(30); desk.turn() }
    same(desk.told(), [.init(release: "a", day: "2026-03-10", hour: 9, seconds: 300, done: false)], "Ten pages")
    desk.wait(599); desk.turn()
    same(desk.seconds(), 599, "A slow page")
    desk.wait(601); desk.turn()
    same(desk.seconds(), 0, "Away from the desk")
    desk.wait(20); desk.turn()
    same(desk.seconds(), 20, "And back again")
    print("A slow page counts, and an empty chair doesn't.")

    desk.wait(50); desk.show(false)
    desk.wait(300); desk.turn(); desk.show(true)
    desk.wait(40); desk.turn()
    same(desk.seconds(), 90, "Another app in between")
    desk.wait(200); desk.show(false, sure: false); desk.show(true)
    desk.wait(5); desk.turn()
    same(desk.seconds(), 5, "The screen went dark by itself")
    desk.show(true); desk.show(true)
    desk.wait(7); desk.open("")
    desk.wait(100); desk.turn(); desk.open("b"); desk.wait(8); desk.open("c"); desk.wait(9); desk.turn()
    same(desk.told().map { "\($0.release) \($0.seconds)" }, ["a 7", "b 8", "c 9"], "Each chapter has its own")
    print("Hidden windows, a dark screen and the shelf count for nothing.")

    // Two sides open is one person reading, so they never add up to more than the time that passed.
    for n in 0..<20 { desk.open(n % 2 == 0 ? "left" : "right"); desk.wait(10); desk.turn() }
    same(desk.seconds(), 200, "Two sides")

    desk = Desk("Europe/London", "2026-12-31T23:58:00Z")
    desk.show(true); desk.open("a"); desk.wait(300); desk.turn()
    same(desk.told(), [.init(release: "a", day: "2026-12-31", hour: 23, seconds: 120, done: false), .init(release: "a", day: "2027-01-01", hour: 0, seconds: 180, done: false)], "Over midnight")
    print("Midnight and the hour split what runs over them.")

    // The clocks go on an hour at 01:00, so there's no hour 1 that night. In October there are two.
    desk = Desk("Europe/London", "2026-03-29T00:57:00Z")
    desk.show(true); desk.open("a"); desk.wait(360); desk.turn()
    same(desk.told().map { [$0.hour, $0.seconds] }, [[0, 180], [2, 180]], "Clocks going forward")
    desk = Desk("Europe/London", "2026-10-25T00:57:00Z")
    desk.show(true); desk.open("a"); desk.wait(360); desk.turn()
    same(desk.told().map { [$0.hour, $0.seconds] }, [[1, 360]], "Clocks going back")
    desk.wait(30); desk.wall += 86400 * 400; desk.turn()
    same(desk.seconds(), 30, "Somebody set the clock")
    desk.wait(30); desk.wall -= 86400 * 400; desk.turn()
    same(desk.seconds(), 30, "And set it back")
    print("Changing the clock never makes more time, or less.")

    // The whole computer moves to another time zone while Ferry is open, and nobody tells the meter.
    func land(_ zone: String) { setenv("TZ", zone, 1); NSTimeZone.resetSystemTimeZone() }
    land("Europe/London")
    var (trip, noon) = (Meter(), ISO8601DateFormatter().date(from: "2026-03-10T16:00:00Z")!)
    trip.open("a", now: 0, wall: noon); trip.show(true, sure: true, now: 0, wall: noon)
    trip.sign(now: 60, wall: noon + 60)
    same(trip.take(all: true).map { "\($0.day) \($0.hour)" }, ["2026-03-10 16"], "Before the flight")
    for (zone, when) in [("Asia/Tokyo", "2026-03-11 1"), ("Asia/Kolkata", "2026-03-10 21"), ("America/Los_Angeles", "2026-03-10 9")] {
      land(zone)
      noon += 60
      trip.sign(now: 60 + noon.timeIntervalSinceReferenceDate, wall: noon)
      trip.sign(now: 120 + noon.timeIntervalSinceReferenceDate, wall: noon + 60)
      trip.finish("a", wall: noon)
      same(trip.take(all: true).map { "\($0.day) \($0.hour) \($0.done)" }, [when + " true"], zone)
      same(trip.day(noon), String(when.prefix(10)), "Today in \(zone)")
    }
    // The clocks change where you are now, and not where you started. In London that was a week later.
    noon = ISO8601DateFormatter().date(from: "2026-11-01T08:57:00Z")!
    trip.sign(now: 1e10, wall: noon); trip.sign(now: 1e10 + 360, wall: noon + 360)
    same(trip.take(all: true).map { [$0.hour, $0.seconds] }, [[1, 360]], "The hour that comes twice in Los Angeles")
    print("Days and hours follow you to another time zone, and its clock changes.")

    // It's written about once a minute, and the odd parts of a second aren't lost on the way.
    desk.open("z")
    var kept = 0
    for _ in 0..<1000 {
      desk.wait(1.37); desk.turn()
      let times = desk.meter.take(all: false)
      precondition(times.isEmpty || times.reduce(0) { $0 + $1.seconds } >= 58, "Written too often")
      kept += times.reduce(0) { $0 + $1.seconds }
    }
    kept += desk.seconds()
    precondition(abs(kept - 1370) <= 1, "\(kept) of 1370")
    desk.meter.finish("z", wall: desk.wall)
    same(desk.meter.take(all: false).map(\.done), [true], "An end is written at once")
    same(desk.meter.take(all: false).count, 0, "And only once")
    desk.show(false); desk.meter.finish("z", wall: desk.wall)
    same(desk.told().count, 0, "Nobody finished it")
    print("A crash loses about a minute, and no end is written twice.")
  }
}
