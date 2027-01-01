import CoreGraphics

/// The ferry sails as you scroll, comes back the same way, and is always tied up in time.
@main struct CheckSail {
  static func main() {
    let way: CGFloat = 250
    for tall in stride(from: CGFloat(480), through: 1400, by: 20) {
      for joined in [true, false] {
        func part(_ start: CGFloat) -> CGFloat { Sail.part(start: start, way: way, tall: tall, joined: joined) }
        precondition(part(tall) == 0, "It left before you saw it")
        var last: CGFloat = 0
        for start in stride(from: tall, through: -way, by: -4) {
          let now = part(start)
          precondition(now >= last && now <= 1, "It went back on its own")
          precondition(now - last < 0.2, "It jumped \(now - last)")
          last = now
        }
        precondition(last == 1, "It never got there")
        // With no chapter under it the list ends, and this is as far up as the stop can come.
        if !joined { precondition(part(tall - Sail.room - way - Sail.size) == 1, "The list ended before it got there") }
      }
    }
    precondition(Sail.part(start: 10, way: 0, tall: 800, joined: true) == 0)
    print("The ferry goes as far as you scroll, either way, and is there before the list ends.")

    var many: [Int] = []
    for down in 0..<Grain.deep { many.append((0..<4).filter { Grain.on($0, down) }.count) }
    let bands = stride(from: 0, to: Grain.deep, by: 4).map { many[$0..<$0 + 4].reduce(0, +) }
    precondition(bands == bands.sorted() && bands[0] <= 3 && bands[3] >= 13, "The edge isn't even: \(bands)")
    print("A page's edge fills in evenly, from almost nothing to almost all.")
  }
}
