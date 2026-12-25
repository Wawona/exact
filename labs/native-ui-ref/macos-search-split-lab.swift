import AppKit
import Foundation

// Standalone zero-product AppKit reference lab for NSSearchField sizing
// and NSSplitViewController divider/collapse/route-swap invariants.
// Run with: swift labs/native-ui-ref/macos-search-split-lab.swift [output-json-path]

let outPath = CommandLine.arguments.count > 1 ? CommandLine.arguments[1] : "/tmp/exact3-macos-search-split-lab.json"

@MainActor
func runLab() -> [String: Any] {
  let app = NSApplication.shared
  app.setActivationPolicy(.prohibited)

  let win = NSWindow(
    contentRect: NSRect(x: 0, y: 0, width: 1100, height: 760),
    styleMask: [.titled, .closable, .miniaturizable, .resizable],
    backing: .buffered,
    defer: false)
  win.appearance = NSAppearance(named: .darkAqua)
  win.center()
  let frameBefore = win.frame

  // Build NSSplitViewController matching host/macos/swift/MacSidebarSplit.swift
  let sidebarHost = NSView()
  let detailHost = NSView()
  let sideVC = NSViewController()
  sideVC.view = sidebarHost
  let detVC = NSViewController()
  detVC.view = detailHost

  let ctrl = NSSplitViewController()
  let sItem = NSSplitViewItem(sidebarWithViewController: sideVC)
  sItem.allowsFullHeightLayout = true
  sItem.canCollapse = true
  sItem.collapseBehavior = .useConstraints
  sItem.minimumThickness = 180
  sItem.maximumThickness = 320
  sItem.holdingPriority = NSLayoutConstraint.Priority(260)

  let dItem = NSSplitViewItem(viewController: detVC)
  dItem.minimumThickness = 320
  dItem.holdingPriority = .defaultLow

  ctrl.splitView.isVertical = true
  ctrl.splitView.dividerStyle = .thin
  ctrl.addSplitViewItem(sItem)
  ctrl.addSplitViewItem(dItem)

  win.contentViewController = ctrl
  win.styleMask.insert(.fullSizeContentView)
  win.toolbarStyle = .unified
  win.setFrame(frameBefore, display: true)
  ctrl.view.layoutSubtreeIfNeeded()
  ctrl.splitView.setPosition(216, ofDividerAt: 0)
  win.layoutIfNeeded()

  let initialFrame = win.frame
  var dividerLog: [[String: Double]] = []
  var failures: [String] = []

  // 1. Divider sweep across 7 intermediate widths hitting both limits
  let widths: [CGFloat] = [180, 200, 216, 240, 265, 290, 320]
  for target in widths {
    ctrl.splitView.setPosition(target, ofDividerAt: 0)
    ctrl.view.layoutSubtreeIfNeeded()
    let sw = Double(sidebarHost.frame.width)
    let dw = Double(detailHost.frame.width)
    dividerLog.append(["target": Double(target), "sidebar": sw, "detail": dw, "win_w": Double(win.frame.width)])
    if abs(sw - Double(target)) > 1.0 {
      failures.append("divider target \(target) got sidebar \(sw)")
    }
    if abs(win.frame.width - initialFrame.width) > 0.5 {
      failures.append("window width drifted at divider \(target): \(win.frame.width)")
    }
  }

  // Restore 216pt before collapse/expand
  ctrl.splitView.setPosition(216, ofDividerAt: 0)
  ctrl.view.layoutSubtreeIfNeeded()

  // 2. Collapse/expand 10x
  for i in 1...10 {
    sItem.isCollapsed = true
    ctrl.view.layoutSubtreeIfNeeded()
    if abs(win.frame.width - initialFrame.width) > 0.5 {
      failures.append("collapse \(i) changed win.frame.width to \(win.frame.width)")
    }
    sItem.isCollapsed = false
    ctrl.view.layoutSubtreeIfNeeded()
    if abs(win.frame.width - initialFrame.width) > 0.5 {
      failures.append("expand \(i) changed win.frame.width to \(win.frame.width)")
    }
    if abs(sidebarHost.frame.width - 216.0) > 1.0 {
      failures.append("expand \(i) lost sidebar width: \(sidebarHost.frame.width)")
    }
  }

  // 3. Simulated Add/Edit/Cancel 10x expanded + 10x collapsed (detail content swap only)
  func swapDetailLoop(collapsed: Bool, label: String) {
    sItem.isCollapsed = collapsed
    ctrl.view.layoutSubtreeIfNeeded()
    let savedSide = sidebarHost.frame.width
    for i in 1...10 {
      let form = NSView(frame: NSRect(x: 0, y: 0, width: 560, height: 600))
      detailHost.subviews.forEach { $0.removeFromSuperview() }
      detailHost.addSubview(form)
      ctrl.view.layoutSubtreeIfNeeded()
      if abs(win.frame.width - initialFrame.width) > 0.5 || abs(win.frame.height - initialFrame.height) > 0.5 {
        failures.append("\(label) \(i) changed win.frame to \(win.frame)")
      }
      if sItem.isCollapsed != collapsed {
        failures.append("\(label) \(i) changed collapsed state")
      }
      if !collapsed && abs(sidebarHost.frame.width - savedSide) > 1.0 {
        failures.append("\(label) \(i) changed sidebar width \(sidebarHost.frame.width)")
      }
      detailHost.subviews.forEach { $0.removeFromSuperview() }
      ctrl.view.layoutSubtreeIfNeeded()
    }
  }
  swapDetailLoop(collapsed: false, label: "add-edit-expanded")
  swapDetailLoop(collapsed: true, label: "add-edit-collapsed")
  sItem.isCollapsed = false
  ctrl.view.layoutSubtreeIfNeeded()

  // 4. Outer window resize sweep
  var resizeLog: [[String: Double]] = []
  for sz in [NSSize(width: 800, height: 600), NSSize(width: 1400, height: 850), NSSize(width: 620, height: 500), NSSize(width: 1100, height: 760)] {
    win.setContentSize(sz)
    ctrl.view.layoutSubtreeIfNeeded()
    resizeLog.append([
      "req_w": Double(sz.width),
      "req_h": Double(sz.height),
      "win_w": Double(win.frame.width),
      "side_w": Double(sidebarHost.frame.width),
      "det_w": Double(detailHost.frame.width),
    ])
  }

  // 5. Measure native NSSearchField reference sizing
  var searchMetrics: [[String: Any]] = []
  for (name, cs, h) in [
    ("regular@24", NSControl.ControlSize.regular, CGFloat(24)),
    ("regular@28", .regular, CGFloat(28)),
    ("large@28", .large, CGFloat(28)),
  ] {
    let sf = NSSearchField(frame: NSRect(x: 0, y: 0, width: 200, height: h))
    sf.controlSize = cs
    sf.bezelStyle = .roundedBezel
    sf.placeholderString = "Search"
    let cell = sf.cell as! NSSearchFieldCell
    let textRect = cell.searchTextRect(forBounds: sf.bounds)
    let iconRect = cell.searchButtonRect(forBounds: sf.bounds)
    searchMetrics.append([
      "preset": name,
      "intrinsic_height_pt": Double(sf.intrinsicContentSize.height),
      "frame_height_pt": Double(h),
      "text_rect_y_pt": Double(textRect.origin.y),
      "text_rect_h_pt": Double(textRect.size.height),
      "icon_w_pt": Double(iconRect.size.width),
      "icon_h_pt": Double(iconRect.size.height),
    ])
  }

  return [
    "pass": failures.isEmpty,
    "initial_frame": ["x": Double(initialFrame.origin.x), "y": Double(initialFrame.origin.y), "w": Double(initialFrame.width), "h": Double(initialFrame.height)],
    "divider_sweep": dividerLog,
    "resize_sweep": resizeLog,
    "search_metrics": searchMetrics,
    "failures": failures,
  ]
}

let result = MainActor.assumeIsolated { runLab() }
let data = try JSONSerialization.data(withJSONObject: result, options: [.prettyPrinted, .sortedKeys])
try data.write(to: URL(fileURLWithPath: outPath))
print(String(data: data, encoding: .utf8)!)
exit((result["pass"] as? Bool) == true ? 0 : 1)
