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

    // The light goes from the one stop to the other, and there's only ever about one of it.
    for i in 0...1000 {
      let light = Crossing.light(CGFloat(i) / 1000)
      for much in [light.last, light.next, light.tail] { precondition((0...1).contains(much)) }
      precondition(light.last * light.next == 0, "Both stops had the light")
    }
    precondition(Crossing.light(0) == (1, 0, 0) && Crossing.light(1) == (0, 1, 0), "The light didn't get there")
    precondition(Sail.gathered(start: 800, tall: 800) == 0 && Sail.gathered(start: 800 * 0.84, tall: 800) > 0.999, "It cast off without its light")

    func rings(_ parts: [CGFloat]) -> [Crossing.Ring] {
      var trip = Crossing()
      return parts.compactMap { trip.ring($0) }
    }
    let over = (0...200).map { CGFloat($0) / 200 }
    precondition(rings(over) == [.init(stop: .last, arrives: false), .init(stop: .next, arrives: true)], "It should ring once as it goes and once as it comes")
    precondition(rings(over.reversed()) == [.init(stop: .next, arrives: false), .init(stop: .last, arrives: true)], "Going back isn't the same")
    for near in [CGFloat(0.01), 0.08, 0.5, 0.92, 0.99] {
      let shaky = (0..<400).map { near + ($0 % 2 == 0 ? 0.02 : -0.02) }
      precondition(rings(shaky).count <= 1, "A hand that isn't steady rang it at \(near)")
      precondition(rings([near]).isEmpty, "It rang as it came onto the screen")
    }
    print("The light goes across once, either way, and rings once at each end.")

    for wide in [CGFloat(390), 754, 1120, 1600] {
      let route = Sail.route(wide), words = CGRect(x: route + 18, y: 74, width: min(320, wide - route - 18), height: 220)
      for x in stride(from: CGFloat(1), to: wide, by: 2) {
        for y in stride(from: CGFloat(1), to: 380, by: 2) {
          let much = Grain.spare(x, y, words: words, route: route, deep: y)
          precondition((0...1).contains(much))
          if words.contains(CGPoint(x: x, y: y)) || abs(x - route) < 3 { precondition(much == 0, "There's a square behind the words or the route") }
        }
      }
    }
    var last: CGFloat = 1
    for down in stride(from: -Grain.page, through: Grain.stop, by: 2) {
      let now = Grain.much(down)
      precondition(now <= last && last - now < 0.02, "There's an edge at \(down)")
      last = now
    }
    precondition(Grain.much(-Grain.page) == 1 && last == 0, "It doesn't start or end")
    // Each of the 64 places has its turn, so it fills evenly.
    for much in 0...64 {
      let count = (0..<64).filter { Grain.on($0 % 8, $0 / 8, CGFloat(much) / 64) }.count
      precondition(count == much, "\(count) squares, and it should be \(much)")
    }
    precondition(Grain.point(off: 0, down: -Grain.route) == 0 && Grain.point(off: 60, down: 0) == 0, "The route's own point has an edge")
    print("A page thins out evenly into the stop, and never behind its words.")
  }
}
