import Foundation

@main struct CheckRound {
  static func main() async {
    func row(_ more: String) -> String { #"{"coming":[{"paused":false,"stuck":null\#(more)}]}"# }
    let idle = #"{"sending_to":0}"#
    precondition(!Round.moving(coming: #"{"coming":[]}"#, state: idle))
    precondition(Round.moving(coming: row(""), state: idle))
    precondition(!Round.moving(coming: #"{"coming":[{"paused":true,"stuck":null}]}"#, state: idle), "what waits for Wi-Fi isn't moving")
    precondition(!Round.moving(coming: #"{"coming":[{"paused":false,"stuck":"nobody answers"}]}"#, state: idle))
    precondition(Round.moving(coming: #"{"coming":[]}"#, state: #"{"sending_to":1}"#), "another device is fetching from here")
    precondition(!Round.moving(coming: #"{"error":"Nothing is open"}"#, state: "null"))
    // It gives the time back before the system takes it, and says it wasn't all of it.
    let began = ContinuousClock.now
    let all = await Round.go(within: .seconds(1)) { name, _ in name == "coming" ? #"{"coming":[{"paused":false}]}"# : "{}" }
    precondition(!all && ContinuousClock.now - began < .seconds(3))
    precondition(Round.most < .seconds(30))
    print("The moment a phone is given is used and given back")
  }
}
