import XCTest

/// Real Siri Remote / Focus Engine path for the stock TV lab.
/// Does not use -StockTab launch shortcuts or in-process AX dumps.
final class StockRemoteTests: XCTestCase {
  private var app: XCUIApplication!

  override func setUpWithError() throws {
    continueAfterFailure = false
    app = XCUIApplication()
    app.launchArguments = ["-StockUITest"]
    app.launch()
  }

  func testRemoteFocusSelectionFilterBackAndPersistence() throws {
    let remote = XCUIRemote.shared

    // Machines: first row focused after launch.
    let apple = app.cells["machine.apple-container"]
    XCTAssertTrue(apple.waitForExistence(timeout: 8), "Apple Container row missing")
    waitFocus(apple, "Focus should land on Apple Container")
    dumpAX("machines")
    signal("machines")

    remote.press(.down)
    let desk = app.cells["machine.desk"]
    XCTAssertTrue(desk.waitForExistence(timeout: 3))
    waitFocus(desk, "Desktop Linux should take focus after Down")
    dumpAX("machines-down")

    remote.press(.select)
    let detail = app.staticTexts["detail.body"]
    XCTAssertTrue(detail.waitForExistence(timeout: 5), "Selection detail did not push")
    dumpAX("selection")
    signal("selection")

    let back = app.buttons["detail.back"]
    XCTAssertTrue(back.waitForExistence(timeout: 4), "Detail Back missing")
    if !back.hasFocus {
      remote.press(.down)
    }
    remote.press(.select)
    // tvOS Menu also pops when detail owns focus; Select on Back is the
    // observable native path if Menu is consumed by the tab bar.
    var backOnList = apple.waitForExistence(timeout: 4) || desk.waitForExistence(timeout: 2)
    if !backOnList {
      remote.press(.menu)
      backOnList = apple.waitForExistence(timeout: 4) || desk.waitForExistence(timeout: 2)
    }
    if !backOnList {
      XCTContext.runActivity(named: "hierarchy-after-menu") { _ in
        print(app.debugDescription)
      }
    }
    XCTAssertTrue(backOnList, "Menu should pop selection back to Machines")
    dumpAX("selection-back")
    signal("selection-back")

    focusTab("Settings", remote: remote)
    let cursor = app.cells["settings.cursor"]
    XCTAssertTrue(cursor.waitForExistence(timeout: 6), "Settings list missing after remote tab")
    dumpAX("settings")
    signal("settings")

    let before = cursor.label
    remote.press(.select)
    XCTAssertTrue(cursor.waitForExistence(timeout: 3))
    let after = cursor.label
    XCTAssertNotEqual(before, after, "Select should toggle Show Virtual Cursor")

    // Relaunch: Settings value must persist.
    app.terminate()
    app.launch()
    focusTab("Settings", remote: remote)
    let cursorAgain = app.cells["settings.cursor"]
    XCTAssertTrue(cursorAgain.waitForExistence(timeout: 6))
    XCTAssertEqual(cursorAgain.label, after, "Cursor toggle should persist across relaunch")
    dumpAX("settings-persist")
    signal("settings-persist")

    // Search tab, filter to Lab, select, Back.
    focusTab("Search", remote: remote)
    dumpAX("search")
    signal("search")

    // tvOS typeText does not drive the linear keyboard. Spell "lab" with remote.
    XCTAssertTrue(app.searchFields.firstMatch.waitForExistence(timeout: 4))
    typeLinearKeyboard("lab", remote: remote)
    let labHit = app.cells["search.hit.lab-box"]
    XCTAssertTrue(labHit.waitForExistence(timeout: 6), "Filter 'lab' should leave Lab box")
    XCTAssertFalse(
      app.cells["search.hit.desktop-linux"].exists,
      "Filter 'lab' should hide Desktop Linux")
    dumpAX("search-filter")
    signal("search-filter")

    if !labHit.hasFocus {
      remote.press(.down)
    }
    remote.press(.select)
    XCTAssertTrue(app.staticTexts["detail.body"].waitForExistence(timeout: 5))
    remote.press(.menu)
    dumpAX("search-back")
    signal("search-back")
  }

  /// Walk Up to the tab bar, then Left/Right onto the named tab, then Select.
  /// tvOS tab buttons often omit `hasFocus`, so this uses existence + destination wait.
  private func focusTab(_ name: String, remote: XCUIRemote) {
    let tab = app.buttons[name]
    XCTAssertTrue(tab.waitForExistence(timeout: 4), "Tab \(name) missing")
    // Focusing the current tvOS tab lasts ~300ms, then focus returns to content.
    // Count Ups from the known focused control, then Right/Left with no XCUI
    // query in between the last Up and the lateral tab move.
    var ups = 3
    if isFocused(app.buttons["machines.pin"]) || isFocused(app.cells["settings.cursor"])
      || isFocused(app.searchFields.firstMatch)
    {
      ups = 1
    } else if isFocused(app.cells["machine.apple-container"]) {
      ups = 2
    } else if isFocused(app.cells["settings.motion"]) {
      ups = 2
    }
    for i in 0..<ups {
      remote.press(.up)
      // Last Up focuses the current tab for ~300ms. Do not wait it out.
      if i < ups - 1 {
        RunLoop.current.run(until: Date().addingTimeInterval(0.15))
      }
    }
    switch name {
    case "Machines":
      remote.press(.left)
      remote.press(.left)
    case "Settings":
      remote.press(.right)
    case "Search":
      // From Machines: Right to Settings, Right to Search. From Settings: one Right.
      if ups == 1 && app.buttons["Settings"].exists && !app.cells["machine.apple-container"].exists {
        remote.press(.right)
      } else if app.cells["settings.cursor"].exists {
        remote.press(.right)
      } else {
        remote.press(.right)
        RunLoop.current.run(until: Date().addingTimeInterval(0.2))
        remote.press(.right)
      }
    default:
      XCTFail("unknown tab \(name)")
    }
    RunLoop.current.run(until: Date().addingTimeInterval(0.5))
    dumpAX("tab-up-\(name.lowercased())")
    // Select only if the destination content is not already showing.
    let landed: Bool
    switch name {
    case "Settings": landed = app.cells["settings.cursor"].exists
    case "Search": landed = app.searchFields.firstMatch.exists || app.cells["search.hit.lab-box"].exists
    default: landed = app.cells["machine.apple-container"].exists
    }
    if !landed {
      remote.press(.select)
    }
    print(
      "STOCK_TAB \(name) settings=\(app.cells["settings.cursor"].exists) search=\(app.searchFields.firstMatch.exists)"
    )
  }

  private func tabBarHasFocus() -> Bool {
    focusedTabName() != nil
  }

  private func isFocused(_ element: XCUIElement) -> Bool {
    element.exists && element.hasFocus
  }

  /// tvOS search keyboard starts on "a". Move and Select each letter.
  private func typeLinearKeyboard(_ text: String, remote: XCUIRemote) {
    let letters = Array("abcdefghijklmnopqrstuvwxyz")
    var index = 0
    for ch in text.lowercased() {
      guard let target = letters.firstIndex(of: ch) else { continue }
      while index < target {
        remote.press(.right)
        index += 1
        RunLoop.current.run(until: Date().addingTimeInterval(0.08))
      }
      while index > target {
        remote.press(.left)
        index -= 1
        RunLoop.current.run(until: Date().addingTimeInterval(0.08))
      }
      remote.press(.select)
      RunLoop.current.run(until: Date().addingTimeInterval(0.12))
    }
  }

  private func focusedTabName() -> String? {
    for title in ["Machines", "Settings", "Search"] {
      if isFocused(app.buttons[title]) { return title }
    }
    return nil
  }

  private func focusedContentId() -> String? {
    for cell in app.cells.allElementsBoundByIndex where cell.hasFocus {
      return cell.identifier
    }
    for button in app.buttons.allElementsBoundByIndex where button.hasFocus {
      return button.identifier.isEmpty ? button.label : button.identifier
    }
    return nil
  }

  private func waitFocus(_ element: XCUIElement, _ message: String) {
    let deadline = Date().addingTimeInterval(3)
    while Date() < deadline {
      if element.hasFocus { return }
      RunLoop.current.run(until: Date().addingTimeInterval(0.15))
    }
    XCTFail(message)
  }

  private func dumpAX(_ name: String) {
    var rows: [[String: Any]] = []
    var seen = Set<String>()
    var focusedId = ""
    var focusedLabel = ""
    var focusedFrame: [String: Double] = [:]
    let queries: [XCUIElementQuery] = [
      app.cells, app.buttons, app.searchFields, app.keys, app.staticTexts,
    ]
    for query in queries {
      for node in query.allElementsBoundByIndex {
        guard node.exists else { continue }
        let id = node.identifier
        let label = node.label
        // Independent AX: only labeled accessibility elements, never the table.
        if id.isEmpty && label.isEmpty { continue }
        if node.elementType == .staticText && id.isEmpty { continue }
        if node.elementType == .key && label.isEmpty { continue }
        let key = "\(node.elementType.rawValue)|\(id)|\(label)|\(node.frame.origin.y)"
        if seen.contains(key) { continue }
        seen.insert(key)
        let frame = node.frame
        let frameDict: [String: Double] = [
          "x": Double(frame.origin.x),
          "y": Double(frame.origin.y),
          "w": Double(frame.size.width),
          "h": Double(frame.size.height),
        ]
        if node.hasFocus {
          focusedId = id
          focusedLabel = label
          focusedFrame = frameDict
        }
        rows.append([
          "id": id,
          "label": label,
          "type": node.elementType.rawValue,
          "focused": node.hasFocus,
          "exists": node.exists,
          "isAccessibilityElement": true,
          "frame": frameDict,
        ])
      }
    }
    if focusedId.isEmpty && focusedLabel.isEmpty {
      for node in app.descendants(matching: .any).allElementsBoundByIndex where node.hasFocus {
        let label = node.label
        if label.isEmpty { continue }
        focusedId = node.identifier
        focusedLabel = label
        let frame = node.frame
        focusedFrame = [
          "x": Double(frame.origin.x),
          "y": Double(frame.origin.y),
          "w": Double(frame.size.width),
          "h": Double(frame.size.height),
        ]
        break
      }
    }
    let payload: [String: Any] = [
      "source": "xcui-independent",
      "step": name,
      "focusedId": focusedId,
      "focusedLabel": focusedLabel,
      "focusedFrame": focusedFrame,
      "elements": rows,
    ]
    guard let data = try? JSONSerialization.data(
      withJSONObject: payload, options: [.prettyPrinted, .sortedKeys])
    else { return }
    let tmp = URL(fileURLWithPath: NSTemporaryDirectory())
    try? data.write(to: tmp.appendingPathComponent("stock-uitest-ax-\(name).json"))
    // Host reads AX JSON from the test log (sandbox may hide NSTemporaryDirectory).
    if let text = String(data: data, encoding: .utf8) {
      print("STOCK_AX_BEGIN \(name)")
      print(text)
      print("STOCK_AX_END \(name)")
    }
    let attachment = XCTAttachment(data: data, uniformTypeIdentifier: "public.json")
    attachment.name = "ax-xcui-\(name).json"
    attachment.lifetime = .keepAlways
    add(attachment)
  }

  private func signal(_ step: String) {
    print("STOCK_STEP \(step)")
    // Give the host watcher time to simctl-screenshot this remote state.
    RunLoop.current.run(until: Date().addingTimeInterval(1.6))
  }
}
