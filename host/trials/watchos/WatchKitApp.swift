import WatchKit
import CoreText

private func measureText(
  _ bytes: UnsafePointer<UInt8>?, _ count: Int, _ size: Float, _ width: Float,
  _ out: UnsafeMutablePointer<ExactSceneMetrics>?
) {
  let text = String(decoding: UnsafeBufferPointer(start: bytes, count: count), as: UTF8.self)
  let font = CTFontCreateUIFontForLanguage(.system, CGFloat(size), nil)!
  let run = NSAttributedString(string: text, attributes: [.init(kCTFontAttributeName as String): font])
  let framesetter = CTFramesetterCreateWithAttributedString(run)
  let measured = CTFramesetterSuggestFrameSizeWithConstraints(
    framesetter, CFRange(), nil, CGSize(width: CGFloat(width), height: .greatestFiniteMagnitude), nil)
  let height = ceil(measured.height)
  out?.pointee = ExactSceneMetrics(width: Float(ceil(measured.width)),
    height: Float(height), baseline: Float(min(height, CTFontGetAscent(font))))
}

@MainActor final class ExactLabelRow: NSObject {
  @IBOutlet var label: WKInterfaceLabel!
}

@MainActor final class ExactActionRow: NSObject {
  @IBOutlet var button: WKInterfaceButton!
  var activate: (() -> Void)?
  @IBAction func pressed() { activate?() }
}

@MainActor final class ExactWatchController: WKInterfaceController {
  @IBOutlet var table: WKInterfaceTable!
  @IBOutlet var status: WKInterfaceLabel!
  private lazy var driver = WatchDriver(plan: Bundle.main.bundleURL.appendingPathComponent("watch.plan"),
                                       measure: measureText)
  private var frame: WatchFrame?
  private var rowTypes = [String]()
  private var rowIDs = [UInt32]()
  private var busy = false
  private var terminal = false

  override func awake(withContext context: Any?) {
    super.awake(withContext: context)
    let screen = WKInterfaceDevice.current().screenBounds.size
    // WatchKit lays out native rows in its own usable content region, not a
    // custom pixel canvas. The measured Contract viewport is still shared.
    post(.size(WatchSize(width: Float(screen.width), height: Float(screen.height), font: 17)))
  }

  private func fail(_ message: String) {
    terminal = true
    table.setHidden(true)
    status.setText(message)
    status.setHidden(false)
  }

  private func post(_ event: WatchEvent) {
    guard !busy, !terminal else { return }
    busy = true
    Task { @MainActor [weak self] in
      guard let self else { return }
      defer { self.busy = false }
      do {
        if let next = try await self.driver.send(event) {
          try self.render(next)
          // Acknowledge the applied native projection, not a fabricated GPU-present timestamp.
          _ = try await self.driver.send(.shown(next.ack))
        }
      } catch { self.fail(String(describing: error)) }
    }
  }

  private func render(_ next: WatchFrame) throws {
    let rows = next.items.filter { !$0.hidden }
    guard rows.count <= 128 else { throw WatchRefusal("WatchKit trial row limit exceeded.") }
    let types = rows.map { $0.target == nil ? "label" : "action" }
    let ids = rows.map(\.id)
    // Avoid rebuilding the native table when only text or enabled state changes.
    if rowTypes != types || rowIDs != ids {
      table.setRowTypes(types)
      rowTypes = types
      rowIDs = ids
    }
    for (index, item) in rows.enumerated() {
      let native = table.rowController(at: index)
      let name = item.name.isEmpty ? item.title : item.name
      if let target = item.target, let row = native as? ExactActionRow {
        row.button.setTitle(item.isField && item.title.isEmpty ? name : item.title)
        row.button.setAccessibilityLabel(name)
        row.button.setEnabled(item.enabled)
        row.activate = { [weak self] in
          guard let self, !self.busy, !self.terminal,
                self.frame?.ack.revision == next.ack.revision else { return }
          if item.isField {
            self.presentTextInputController(withSuggestions: nil, allowedInputMode: .plain) { [weak self] result in
              guard let self, let value = result?.first as? String,
                    self.frame?.ack.revision == next.ack.revision else { return }
              self.post(.text(target, value))
            }
          } else { self.post(.press(target)) }
        }
      } else if item.target == nil, let row = native as? ExactLabelRow {
        row.label.setText(item.title)
        row.label.setAccessibilityLabel(name)
      } else { throw WatchRefusal("Native row template mismatch at \(index).") }
    }
    frame = next
    status.setHidden(true)
  }
}

final class ExactWatchDelegate: NSObject, WKApplicationDelegate {}
@main struct ExactWatchKitMain {
  static func main() {
    WKApplicationMain(CommandLine.argc, CommandLine.unsafeArgv, NSStringFromClass(ExactWatchDelegate.self))
  }
}
