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
    XCTAssertTrue(app.images["detail.thumb"].waitForExistence(timeout: 3), "Detail thumbnail missing")
    XCTAssertTrue(app.staticTexts["detail.title"].label.contains("Desktop Linux"))
    XCTAssertTrue(detail.label.contains("pairing helper"), "Detail should show one metadata line")
    XCTAssertTrue(app.buttons["detail.pin"].exists, "Detail Pin missing")
    XCTAssertTrue(app.buttons["detail.edit"].exists, "Detail Edit missing")
    XCTAssertTrue(app.buttons["detail.open"].exists, "Detail Open missing")
    dumpAX("selection")
    signal("selection")

    let edit = app.buttons["detail.edit"]
    focusButton(edit, remote: remote, fallback: .right)
    XCTAssertTrue(edit.hasFocus, "Remote should focus Edit")
    remote.press(.select)
    XCTAssertTrue(
      app.staticTexts["detail.title"].waitForExistence(timeout: 3)
        && app.staticTexts["detail.title"].label.contains("edited"),
      "Edit should rename the fixture row")

    let detailPin = app.buttons["detail.pin"]
    XCTAssertTrue(detailPin.waitForExistence(timeout: 3), "Detail Pin missing")
    focusButton(detailPin, remote: remote, fallback: .left)
    XCTAssertTrue(detailPin.hasFocus, "Remote should focus Pin")
    remote.press(.select)
    XCTAssertTrue(
      detailPin.waitForExistence(timeout: 3) && detailPin.label.contains("Unpin"),
      "Pin should mark the selected machine")

    let back = app.buttons["detail.back"]
    XCTAssertTrue(back.waitForExistence(timeout: 4), "Detail Back missing")
    focusButton(back, remote: remote, fallback: .left)
    XCTAssertTrue(back.hasFocus, "Remote should focus Back")
    remote.press(.select)
    XCTAssertTrue(desk.waitForExistence(timeout: 4), "Back should return to Machines")
    RunLoop.current.run(until: Date().addingTimeInterval(1.2))
    if !desk.hasFocus {
      var focused: [String] = []
      for node in app.descendants(matching: .any).allElementsBoundByIndex where node.hasFocus {
        focused.append("\(node.elementType.rawValue):\(node.identifier):\(node.label)")
        if focused.count >= 4 { break }
      }
      print("STOCK_FOCUS_AFTER_BACK \(focused.joined(separator: " | "))")
      print(app.debugDescription)
    }
    waitFocus(desk, "Desktop Linux should regain focus after Back")
    XCTAssertTrue(desk.label.contains("edited"), "Edited title should show on the list")
    XCTAssertTrue(desk.label.contains("pinned"), "Detail Pin should show on the list")
    dumpAX("selection-back")
    signal("selection-back")

    exerciseAddSortPin(remote: remote)

    if app.buttons["machines.add"].hasFocus || app.buttons["machines.sort"].hasFocus
      || app.buttons["machines.pin"].hasFocus
    {
      remote.press(.down)
    }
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
    // Search can open with a result focused. One Up reaches the linear keyboard.
    // Key buttons often omit hasFocus, so do not walk Up on that signal.
    XCTAssertTrue(
      app.searchFields.firstMatch.waitForExistence(timeout: 4)
        || app.cells["search.hit.apple-container"].waitForExistence(timeout: 2),
      "Search field or results should be visible")
    let focusedHit = app.cells.allElementsBoundByIndex.contains(where: { cell in
      cell.identifier.hasPrefix("search.hit.") && cell.hasFocus
    })
    if focusedHit {
      remote.press(.up)
      RunLoop.current.run(until: Date().addingTimeInterval(0.25))
    }
    typeLinearKeyboard("lab", remote: remote)
    let field = app.searchFields.firstMatch
    let fieldReady = field.waitForExistence(timeout: 3)
    let typed: String
    if fieldReady {
      typed = (field.value as? String) ?? field.label
    } else {
      typed = (app.textFields["search.field"].value as? String) ?? ""
    }
    XCTAssertTrue(
      fieldReady || app.cells["search.hit.lab-box"].exists,
      "Search should stay on the Search tab after typing")
    XCTAssertTrue(typed.localizedCaseInsensitiveContains("lab"), "Search query should be lab, got \(typed)")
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
    waitFocus(labHit, "Lab box should take focus before Select")
    remote.press(.select)
    XCTAssertTrue(app.staticTexts["detail.title"].waitForExistence(timeout: 5))
    XCTAssertTrue(app.staticTexts["detail.title"].label.contains("Lab box"))
    remote.press(.menu)
    XCTAssertTrue(labHit.waitForExistence(timeout: 4), "Menu should return to the Lab box result")
    waitFocus(labHit, "Lab box should own focus after Menu")
    XCTAssertTrue(app.searchFields.firstMatch.exists, "Menu should stay on Search")
    let kept = (app.searchFields.firstMatch.value as? String) ?? ""
    XCTAssertTrue(kept.localizedCaseInsensitiveContains("lab"), "Query should remain lab after Menu")
    dumpAX("search-back")
    signal("search-back")
  }

  /// Add, Sort, and Pin are stock toolbar controls. Exercise each with the remote.
  private func exerciseAddSortPin(remote: XCUIRemote) {
    let apple = app.cells["machine.apple-container"]
    XCTAssertTrue(apple.waitForExistence(timeout: 3))
    let appleWasPinned = apple.label.contains("pinned")
    focusToolbar("machines.pin", remote: remote)
    remote.press(.select)
    XCTAssertTrue(apple.waitForExistence(timeout: 3))
    XCTAssertNotEqual(
      apple.label.contains("pinned"), appleWasPinned,
      "Toolbar Pin should toggle the last focused machine")

    focusToolbar("machines.sort", remote: remote)
    remote.press(.select)
    let lab = app.cells["machine.lab"]
    let laptop = app.cells["machine.laptop"]
    XCTAssertTrue(lab.waitForExistence(timeout: 3) && laptop.waitForExistence(timeout: 3))
    XCTAssertLessThan(lab.frame.minY, laptop.frame.minY, "Sort Name should place Lab box above Travel laptop")
    XCTAssertEqual(app.buttons["machines.sort"].label, "Sort: Name")

    focusToolbar("machines.add", remote: remote)
    remote.press(.select)
    let confirm = app.buttons["machines.add.confirm"]
    XCTAssertTrue(confirm.waitForExistence(timeout: 4), "Add confirm missing")
    if !confirm.hasFocus {
      remote.press(.down)
    }
    remote.press(.select)
    let guest = app.cells["machine.guest-box"]
    XCTAssertTrue(guest.waitForExistence(timeout: 4), "Add should insert Guest box")
    dumpAX("machines-tools")
    signal("machines-tools")
  }

  private func focusToolbar(_ id: String, remote: XCUIRemote) {
    let target = app.buttons[id]
    XCTAssertTrue(target.waitForExistence(timeout: 3), "Toolbar \(id) missing")
    for _ in 0..<8 {
      if target.hasFocus { return }
      if app.buttons["machines.add"].hasFocus || app.buttons["machines.sort"].hasFocus
        || app.buttons["machines.pin"].hasFocus
      {
        break
      }
      remote.press(.up)
      RunLoop.current.run(until: Date().addingTimeInterval(0.12))
    }
    for _ in 0..<4 {
      if target.hasFocus { return }
      remote.press(.left)
      RunLoop.current.run(until: Date().addingTimeInterval(0.1))
    }
    for _ in 0..<4 {
      if target.hasFocus { return }
      remote.press(.right)
      RunLoop.current.run(until: Date().addingTimeInterval(0.1))
    }
    XCTAssertTrue(target.hasFocus, "Remote should focus \(id)")
  }

  private func focusButton(_ button: XCUIElement, remote: XCUIRemote, fallback: XCUIRemote.Button) {
    if button.hasFocus { return }
    for _ in 0..<4 {
      remote.press(fallback)
      RunLoop.current.run(until: Date().addingTimeInterval(0.1))
      if button.hasFocus { return }
    }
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
    } else if isFocused(app.cells["machine.desk"]) {
      ups = 3
    } else if isFocused(app.cells["machine.laptop"]) {
      ups = 4
    } else if isFocused(app.cells["machine.lab"]) {
      ups = 5
    } else if isFocused(app.cells["machine.guest-box"]) {
      ups = 6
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
    // Check destination before the AX dump. The dump takes seconds, and a
    // focused tab can move the screen while that snapshot runs.
    var landed = destinationShowing(name)
    if !landed {
      remote.press(.select)
      RunLoop.current.run(until: Date().addingTimeInterval(0.4))
      landed = destinationShowing(name)
    }
    if name == "Search", !landed {
      // A missed Right can leave the Machines tab focused. Walk back to Search.
      remote.press(.right)
      RunLoop.current.run(until: Date().addingTimeInterval(0.25))
      remote.press(.right)
      RunLoop.current.run(until: Date().addingTimeInterval(0.4))
      landed = destinationShowing(name)
    }
    XCTAssertTrue(landed, "Remote should open \(name)")
    dumpAX("tab-up-\(name.lowercased())")
    print(
      "STOCK_TAB \(name) settings=\(app.cells["settings.cursor"].exists) search=\(app.searchFields.firstMatch.exists)"
    )
  }

  private func destinationShowing(_ name: String) -> Bool {
    switch name {
    case "Settings":
      return app.cells["settings.cursor"].exists
    case "Search":
      return app.searchFields.firstMatch.exists
        || app.cells["search.hit.apple-container"].exists
        || app.cells["search.hit.lab-box"].exists
    case "Machines":
      return app.cells["machine.apple-container"].exists
    default:
      return false
    }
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
      app.cells, app.buttons, app.searchFields, app.keys, app.staticTexts, app.images,
    ]
    for query in queries {
      let count = query.count
      for index in 0..<count {
        let node = query.element(boundBy: index)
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
