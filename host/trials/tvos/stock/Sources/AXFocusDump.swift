import UIKit

/// In-process geometry dump. Supplemental only. Independent AX evidence
/// comes from the XCUI remote test (`ax-xcui-*.json`).
///
/// Note: `UIScreen.focusedView` throws on tvOS 27+. Use the scene focus system.
enum AXFocusDump {
  static func write(from window: UIWindow, to url: URL, tab: String) {
    var rows: [[String: Any]] = []
    walk(window, into: &rows)

    var focusedId: Any = NSNull()
    var focusedLabel: Any = NSNull()
    var focusedFrame: Any = NSNull()
    if let item = window.windowScene?.focusSystem?.focusedItem as? UIView {
      focusedId = item.accessibilityIdentifier as Any
      focusedLabel = item.accessibilityLabel as Any
      focusedFrame = frameDict(item.convert(item.bounds, to: nil))
    }

    let payload: [String: Any] = [
      "source": "in-process-supplemental",
      "tab": tab,
      "focusedId": focusedId,
      "focusedLabel": focusedLabel,
      "focusedFrame": focusedFrame,
      "elements": rows,
      "screen": [
        "width": Double(window.bounds.width),
        "height": Double(window.bounds.height),
        "scale": Double(window.screen.scale),
      ],
    ]
    guard let data = try? JSONSerialization.data(
      withJSONObject: payload, options: [.prettyPrinted, .sortedKeys])
    else { return }
    try? FileManager.default.createDirectory(
      at: url.deletingLastPathComponent(), withIntermediateDirectories: true)
    try? data.write(to: url, options: .atomic)
    NSLog("AXFocusDump wrote %@", url.path)
  }

  private static func walk(_ view: UIView, into rows: inout [[String: Any]]) {
    if let id = view.accessibilityIdentifier, !id.isEmpty {
      rows.append([
        "id": id,
        "label": view.accessibilityLabel as Any,
        "frame": frameDict(view.convert(view.bounds, to: nil)),
        "isAccessibilityElement": view.isAccessibilityElement,
        "focused": view.isFocused,
      ])
    }
    for child in view.subviews {
      walk(child, into: &rows)
    }
  }

  private static func frameDict(_ r: CGRect) -> [String: Double] {
    [
      "x": Double(r.origin.x),
      "y": Double(r.origin.y),
      "w": Double(r.size.width),
      "h": Double(r.size.height),
    ]
  }
}
