import SwiftUI
import Foundation

private func measure(
 _ text: UnsafePointer<UInt8>?, _ count: Int, _ size: Float, _ width: Float,
 _ metrics: UnsafeMutablePointer<ExactSceneMetrics>?
) {
 metrics?.pointee = ExactSceneMetrics(width: min(Float(count) * size / 2, width), height: size, baseline: size * 0.8)
}
@main
struct SearchProof: App {
 var body: some Scene { WindowGroup { ProofView() } }
}
private struct ProofView: View {
 @State private var result = "Running"
 var body: some View {
  Text(result).task {
   do {
    let driver = WatchDriver(plan: Bundle.main.bundleURL.appendingPathComponent("Search.plan"), measure: measure)
    let initial = try await driver.send(.size(WatchSize(width: 160, height: 190, font: 17)))!
    guard let f = initial.items.first(where:{ $0.isField }), let t = f.target, f.enabled else { throw WatchRefusal("initial field not enabled") }
    precondition(initial.items.contains { $0.title == "Query: " || $0.title == "Query:" })
    let _ = try await driver.send(.shown(initial.ack))
    let disabledButton = initial.items.first(where: { $0.title == "Clear" })!.target!
    let wrongTarget = try await driver.send(.text(disabledButton, "wrong"))
    precondition(wrongTarget == nil)
    let wrongPress = try await driver.send(.press(t))
    precondition(wrongPress == nil)
    var stale = t; stale.generation &+= 1
    let staleResult = try await driver.send(.text(stale,"wrong"))
    precondition(staleResult == nil)
    let next = try await driver.send(.text(t, "Linux"))!
    precondition(next.items.contains { $0.title == "Query: Linux" })
    precondition(next.items.first(where: { $0.isField })?.title == "Linux")
    let _ = try await driver.send(.shown(next.ack))
    let nextTarget = next.items.first(where: { $0.isField })!.target!
    let unicode = try await driver.send(.text(nextTarget, "🚀"))!
    precondition(unicode.items.contains { $0.title == "Query: 🚀" })
    let _ = try await driver.send(.shown(unicode.ack))
    let clear = try await driver.send(.text(unicode.items.first(where: {$0.isField})!.target!, ""))!
    precondition(clear.items.first(where: {$0.isField})?.title == "")
    precondition(clear.items.first(where: {$0.title == "Clear"})?.enabled == false)
    for fixture in ["Password", "OrdinaryField"] {
      let other = WatchDriver(plan: Bundle.main.bundleURL.appendingPathComponent(fixture + ".plan"), measure: measure)
      do {
        _ = try await other.send(.size(WatchSize(width: 160, height: 190, font: 17)))
        throw WatchRefusal("Incorrectly accepted " + fixture)
      } catch let e as WatchRefusal {
        guard e.description.contains("Only nonsecure single-line search") else { throw e }
      }
    }
    let counter = WatchDriver(plan: Bundle.main.bundleURL.appendingPathComponent("Counter.plan"), measure: measure)
    let counterFrame = try await counter.send(.size(WatchSize(width: 184, height: 224, font: 17)))!
    precondition(counterFrame.items.map(\.title) == ["Laps: 0", "Add", "Reset"])
    _ = try await counter.send(.shown(counterFrame.ack))
    let tick = try await counter.send(.press(counterFrame.items[1].target!))!
    precondition(tick.items.map(\.title) == ["Laps: 1", "Add", "Reset"])
    let styled = WatchDriver(plan: Bundle.main.bundleURL.appendingPathComponent("Styled.plan"), measure: measure)
    do {
      _ = try await styled.send(.size(WatchSize(width: 184, height: 224, font: 17)))
      throw WatchRefusal("Style was silently accepted")
    } catch let e as WatchRefusal {
      guard e.description.contains("unstyled") else { throw e }
    }
    result = "PASS: typed search, Unicode, clear, stale/wrong targets, password/plain field refused; counter and style refusal preserved"
   } catch { result = "FAIL: \(error)" }
   let url = FileManager.default.urls(for: .documentDirectory, in: .userDomainMask).first!.appendingPathComponent("search-proof.txt")
   try? result.write(to:url, atomically:true, encoding:.utf8)
  }
 }
}
