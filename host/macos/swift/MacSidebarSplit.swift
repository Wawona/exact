import AppKit
import ObjectiveC

/// Genuine AppKit sidebar split controller (`NSSplitViewController` with
/// `NSSplitViewItem(sidebarWithViewController:)`, translucent OS vibrancy/Liquid
/// Glass material, collapsible divider, and optional pinned `NSSearchField`
/// accessory). Adapted from Exact 2 `SidebarViewsMac` / `SplitItemsMac`.
@MainActor
final class MacSidebarSplitController: NSSplitViewController {
  let sidebarItem: NSSplitViewItem
  let detailItem: NSSplitViewItem
  private(set) var searchAccessory: NSSplitViewItemAccessoryViewController?
  private(set) var searchField: NSSearchField?
  var onResize: ((CGFloat) -> Void)?

  init(sidebar: NSView, detail: NSView, minWidth: CGFloat = 190, maxWidth: CGFloat = 320) {
    let sideVC = NSViewController()
    sideVC.view = sidebar
    let detailVC = NSViewController()
    detailVC.view = detail
    sidebarItem = NSSplitViewItem(sidebarWithViewController: sideVC)
    sidebarItem.allowsFullHeightLayout = true
    sidebarItem.canCollapse = true
    sidebarItem.collapseBehavior = .useConstraints
    sidebarItem.minimumThickness = minWidth
    sidebarItem.maximumThickness = maxWidth
    sidebarItem.holdingPriority = .defaultLow
    detailItem = NSSplitViewItem(viewController: detailVC)
    detailItem.minimumThickness = 420
    detailItem.holdingPriority = .defaultHigh
    super.init(nibName: nil, bundle: nil)
    splitView.isVertical = true
    splitView.dividerStyle = .thin
    addSplitViewItem(sidebarItem)
    addSplitViewItem(detailItem)
  }

  override func splitViewDidResizeSubviews(_ notification: Notification) {
    super.splitViewDidResizeSubviews(notification)
    guard let win = view.window else { return }
    onResize?(win.contentLayoutRect.width)
  }

  @available(*, unavailable)
  required init?(coder: NSCoder) { fatalError("init(coder:) has not been implemented") }

  func installSearchAccessory(
    placeholder: String = "Search",
    target: AnyObject? = nil,
    action: Selector? = nil
  ) {
    guard searchAccessory == nil else { return }
    let field = NSSearchField()
    field.placeholderString = placeholder
    field.controlSize = .regular
    field.bezelStyle = .roundedBezel
    field.focusRingType = .default
    field.sendsWholeSearchString = false
    field.sendsSearchStringImmediately = true
    field.translatesAutoresizingMaskIntoConstraints = false
    field.target = target
    field.action = action
    let host = NSView()
    host.addSubview(field)
    NSLayoutConstraint.activate([
      field.leadingAnchor.constraint(equalTo: host.leadingAnchor, constant: 10),
      field.trailingAnchor.constraint(equalTo: host.trailingAnchor, constant: -10),
      field.topAnchor.constraint(equalTo: host.topAnchor, constant: 4),
      field.bottomAnchor.constraint(equalTo: host.bottomAnchor, constant: -8),
    ])
    let acc = NSSplitViewItemAccessoryViewController()
    acc.view = host
    sidebarItem.addTopAlignedAccessoryViewController(acc)
    searchAccessory = acc
    searchField = field
  }

  func install(in window: NSWindow) {
    if !window.styleMask.contains(.fullSizeContentView) {
      window.styleMask.insert(.fullSizeContentView)
    }
    window.titlebarAppearsTransparent = true
    window.titleVisibility = .visible
    window.toolbarStyle = .unified
    let size = window.contentView?.frame.size ?? window.frame.size
    view.frame = NSRect(origin: .zero, size: size)
    window.contentViewController = self
  }
}

/// Safari-class primary session tabs using runtime `NSTabBar` + `NSTabBarItem`
/// when available on macOS AppKit, matching Exact 2 `HeaderPrimaryTabsMac`.
@MainActor
final class MacPrimaryTabs: NSObject {
  private(set) var item: NSToolbarItem?
  private var itemObjects: [NSObject] = []
  private var titles: [String] = []
  private var bar: NSObject?
  private var selecting = false
  var onSelect: ((Int) -> Void)?

  static var isAvailable: Bool {
    NSClassFromString("NSTabBar") != nil && NSClassFromString("NSTabBarItem") != nil
  }

  func update(titles newTitles: [String], selectedIndex: Int, identifier: String) -> NSToolbarItem? {
    guard Self.isAvailable, newTitles.count >= 2 else {
      clear()
      return nil
    }
    if item == nil || newTitles != titles {
      let made = NSToolbarItem(itemIdentifier: .init(identifier))
      made.autovalidates = false
      made.label = "Tabs"
      made.paletteLabel = "Tabs"
      guard let barCls = NSClassFromString("NSTabBar") as? NSObject.Type,
        let view = barCls.init() as? NSView
      else {
        clear()
        return nil
      }
      view.translatesAutoresizingMaskIntoConstraints = false
      let barObj = view as NSObject
      if barObj.responds(to: Selector(("setDelegate:"))) {
        barObj.perform(Selector(("setDelegate:")), with: self)
      }
      let shell = NSView(frame: NSRect(x: 0, y: 0, width: 420, height: 30))
      shell.translatesAutoresizingMaskIntoConstraints = false
      shell.addSubview(view)
      NSLayoutConstraint.activate([
        view.leadingAnchor.constraint(equalTo: shell.leadingAnchor),
        view.trailingAnchor.constraint(equalTo: shell.trailingAnchor),
        view.centerYAnchor.constraint(equalTo: shell.centerYAnchor),
        shell.heightAnchor.constraint(equalToConstant: 30),
      ])
      made.view = shell
      item = made
      bar = barObj
      titles = newTitles
      rebuildItems(names: newTitles)
    }
    guard let item, let bar else { return nil }
    selecting = true
    if itemObjects.indices.contains(selectedIndex) {
      bar.perform(Selector(("selectTabBarViewItem:")), with: itemObjects[selectedIndex])
    }
    selecting = false
    return item
  }

  private func rebuildItems(names: [String]) {
    guard let itemCls = NSClassFromString("NSTabBarItem") as? NSObject.Type, let bar else { return }
    itemObjects = names.map { title in
      let tab = itemCls.init()
      if tab.responds(to: Selector(("setLabel:"))) {
        tab.perform(Selector(("setLabel:")), with: title)
      } else {
        tab.setValue(title, forKey: "title")
      }
      return tab
    }
    if bar.responds(to: Selector(("setTabBarViewItems:"))) {
      bar.perform(Selector(("setTabBarViewItems:")), with: itemObjects)
    } else {
      for tab in itemObjects {
        bar.perform(Selector(("addTabBarViewItem:")), with: tab)
      }
    }
  }

  func clear() {
    item = nil
    itemObjects = []
    titles = []
    bar = nil
  }

  @objc(tabBar:didSelectTabBarViewItem:)
  func tabBar(_ tabBar: NSObject, didSelectTabBarViewItem selected: NSObject) {
    guard !selecting, let index = itemObjects.firstIndex(where: { $0 === selected }) else { return }
    onSelect?(index)
  }
}

/// Promotes a wide Contract `role="navigation"` split sidebar column into a genuine
/// AppKit `NSSplitViewController` sidebar (`NSSplitViewItem(sidebarWithViewController:)`,
/// full-height Liquid Glass vibrancy behind the titlebar, `.toggleSidebar`, and
/// `.sidebarTrackingSeparator`). Zero product-specific names.
@MainActor
final class MacWindowSplit {
  private(set) var controller: MacSidebarSplitController?
  private let sidebarHost = NSView()
  private let detailHost = NSView()
  private(set) var sidebarNodeId: UInt32?
  private(set) var detailNodeId: UInt32?
  private(set) weak var hostedSidebar: NSView?
  private(set) weak var hostedDetail: NSView?
  private weak var savedSidebarParent: NSView?
  private var sidebarPins: [NSLayoutConstraint] = []
  private var detailPins: [NSLayoutConstraint] = []
  private var detailLeading: NSLayoutConstraint?
  private var activeSideWidth: CGFloat = 216
  private var lastVisible = false
  private var pendingInstall = false
  private var isInstalling = false
  private var lastWidthBandCompact: Bool?

  /// Window width below which the sidebar auto-collapses natively so the
  /// active detail pane keeps comfortable reading width (Finder/Mail/System Settings).
  private static let compactThreshold: CGFloat = 820

  var hasHostedSidebar: Bool { hostedSidebar != nil && lastVisible }

  var isActive: Bool {
    guard let controller else { return false }
    return !controller.sidebarItem.isCollapsed && hostedSidebar != nil
  }

  func ownsSidebar(_ view: NSView) -> Bool { hostedSidebar === view && isActive }
  func ownsDetail(_ view: NSView) -> Bool { false }

  func sync(_ host: SessionView, _ snapshot: Snapshot) {
    guard !isInstalling,
      let win = host.window as? ExactWindow,
      win.contentViewController === controller || win.contentView === host
    else { return }
    let pair = findActiveSplit(host, snapshot)
    guard let (sideId, detId, sideView, detView, sideWidth) = pair else {
      if lastVisible || hostedSidebar != nil {
        DispatchQueue.main.async { [weak self, weak host] in
          guard let self, let host, !host.retired else { return }
          self.deactivate(host)
        }
      }
      return
    }
    if controller == nil {
      guard !pendingInstall else { return }
      pendingInstall = true
      DispatchQueue.main.async { [weak self, weak host, weak win, weak sideView, weak detView] in
        guard let self, let host, let win, let sideView, let detView, !host.retired else {
          self?.pendingInstall = false
          return
        }
        self.pendingInstall = false
        self.installAndAttach(
          host: host, win: win, sideId: sideId, detId: detId,
          sideView: sideView, detView: detView, sideWidth: sideWidth)
      }
      return
    }
    guard !pendingInstall else { return }
    if hostedSidebar !== sideView || controller?.sidebarItem.isCollapsed == true {
      DispatchQueue.main.async { [weak self, weak host, weak win, weak sideView, weak detView] in
        guard let self, let host, let win, let sideView, let detView, !host.retired else { return }
        self.installAndAttach(
          host: host, win: win, sideId: sideId, detId: detId,
          sideView: sideView, detView: detView, sideWidth: sideWidth)
      }
    }
  }

  private func installAndAttach(
    host: SessionView, win: ExactWindow, sideId: UInt32, detId: UInt32,
    sideView: NSView, detView: NSView, sideWidth: CGFloat
  ) {
    guard !isInstalling else { return }
    isInstalling = true
    defer { isInstalling = false }
    if controller == nil {
      let visible = win.screen?.visibleFrame ?? NSScreen.main?.visibleFrame
      let openSize = ExactWindow.openingRect.size
      let targetSize: NSSize
      if let visible {
        targetSize = NSSize(
          width: min(openSize.width, max(420, visible.width - 24)),
          height: min(openSize.height, max(400, visible.height - 24)))
      } else {
        targetSize = openSize
      }
      let startCompact = targetSize.width < Self.compactThreshold
      sidebarHost.wantsLayer = true
      sidebarHost.layer?.backgroundColor = nil
      detailHost.wantsLayer = true
      detailHost.clipsToBounds = true
      let ctrl = MacSidebarSplitController(
        sidebar: sidebarHost, detail: detailHost, minWidth: 190, maxWidth: 300)
      host.removeFromSuperview()
      host.translatesAutoresizingMaskIntoConstraints = false
      detailHost.addSubview(host)
      let leading = host.leadingAnchor.constraint(equalTo: detailHost.leadingAnchor, constant: -sideWidth)
      detailLeading = leading
      detailPins = [
        leading,
        host.trailingAnchor.constraint(equalTo: detailHost.trailingAnchor),
        host.topAnchor.constraint(equalTo: detailHost.safeAreaLayoutGuide.topAnchor),
        host.bottomAnchor.constraint(equalTo: detailHost.bottomAnchor),
      ]
      NSLayoutConstraint.activate(detailPins)
      ctrl.onResize = { [weak self, weak host] width in
        guard let self, let host, self.lastVisible else { return }
        self.applyAdaptiveCollapse(windowWidth: width, host: host)
      }
      ctrl.view.autoresizingMask = [.width, .height]
      ctrl.view.frame = NSRect(origin: .zero, size: targetSize)
      win.contentViewController = ctrl
      if !win.styleMask.contains(.fullSizeContentView) {
        win.styleMask.insert(.fullSizeContentView)
      }
      win.titlebarAppearsTransparent = true
      win.titleVisibility = .visible
      win.toolbarStyle = .unified
      win.contentMinSize = NSSize(width: 420, height: 400)
      ctrl.sidebarItem.isCollapsed = startCompact
      lastWidthBandCompact = startCompact
      let desired = win.frameRect(forContentRect: NSRect(origin: .zero, size: targetSize))
      let placed: NSRect
      if let visible {
        placed = NSRect(
          x: visible.origin.x + (visible.width - desired.width) * 0.5,
          y: visible.origin.y + (visible.height - desired.height) * 0.5,
          width: desired.width,
          height: desired.height)
      } else {
        let oldFrame = win.frame
        placed = NSRect(
          x: oldFrame.origin.x,
          y: oldFrame.maxY - desired.height,
          width: desired.width,
          height: desired.height)
      }
      if !startCompact {
        let initialSide = targetSize.width < 960 ? max(190, sideWidth - 16) : sideWidth
        ctrl.splitView.setPosition(initialSide, ofDividerAt: 0)
      }
      win.setFrame(placed, display: true)
      DispatchQueue.main.async { [weak self, weak win, weak ctrl, weak host] in
        guard let self, let win, let ctrl, let host else { return }
        ctrl.sidebarItem.isCollapsed = startCompact
        self.lastWidthBandCompact = startCompact
        win.setFrame(placed, display: true)
        if !startCompact {
          let initialSide = targetSize.width < 960 ? max(190, sideWidth - 16) : sideWidth
          ctrl.splitView.setPosition(initialSide, ofDividerAt: 0)
        }
        syncMacToolbarForSplit(host)
      }
      controller = ctrl
    }
    guard let controller else { return }
    activeSideWidth = sideWidth
    if detailLeading?.constant != -sideWidth {
      detailLeading?.constant = -sideWidth
    }
    if hostedSidebar !== sideView {
      restoreSidebar()
      savedSidebarParent = sideView.superview
      sideView.removeFromSuperview()
      sideView.translatesAutoresizingMaskIntoConstraints = false
      sideView.wantsLayer = true
      sideView.layer?.backgroundColor = nil
      sidebarHost.addSubview(sideView)
      sidebarPins = [
        sideView.leadingAnchor.constraint(equalTo: sidebarHost.leadingAnchor),
        sideView.trailingAnchor.constraint(equalTo: sidebarHost.trailingAnchor),
        sideView.topAnchor.constraint(equalTo: sidebarHost.safeAreaLayoutGuide.topAnchor),
        sideView.bottomAnchor.constraint(equalTo: sidebarHost.bottomAnchor),
      ]
      NSLayoutConstraint.activate(sidebarPins)
      hostedSidebar = sideView
      sidebarNodeId = sideId
    }
    hostedDetail = detView
    detailNodeId = detId
    lastVisible = true
    applyAdaptiveCollapse(windowWidth: win.contentLayoutRect.width, host: host)
    syncMacToolbarForSplit(host)
  }

  private func applyAdaptiveCollapse(windowWidth: CGFloat, host: SessionView) {
    guard let controller, windowWidth > 100 else { return }
    let compact = windowWidth < Self.compactThreshold
    if compact != lastWidthBandCompact {
      lastWidthBandCompact = compact
      if compact && !controller.sidebarItem.isCollapsed {
        controller.sidebarItem.isCollapsed = true
      } else if !compact && controller.sidebarItem.isCollapsed {
        controller.sidebarItem.isCollapsed = false
        controller.splitView.setPosition(
          windowWidth < 960 ? max(190, activeSideWidth - 16) : activeSideWidth,
          ofDividerAt: 0)
      }
      syncMacToolbarForSplit(host)
    }
  }

  private func restoreSidebar() {
    NSLayoutConstraint.deactivate(sidebarPins)
    sidebarPins.removeAll()
    if let side = hostedSidebar {
      side.removeFromSuperview()
      side.translatesAutoresizingMaskIntoConstraints = true
      if let parent = savedSidebarParent { parent.addSubview(side) }
    }
    hostedSidebar = nil
    savedSidebarParent = nil
    sidebarNodeId = nil
  }

  private func deactivate(_ host: SessionView) {
    restoreSidebar()
    hostedDetail = nil
    detailNodeId = nil
    let wasVisible = lastVisible
    lastVisible = false
    if let controller, !controller.sidebarItem.isCollapsed {
      controller.sidebarItem.isCollapsed = true
    }
    detailLeading?.constant = 0
    if wasVisible {
      syncMacToolbarForSplit(host)
    }
  }

  private func findActiveSplit(_ host: SessionView, _ snapshot: Snapshot)
    -> (UInt32, UInt32, NSView, NSView, CGFloat)?
  {
    let activeRoutes = host.routeRoots.visible.isEmpty ? host.routeRoots.toolbarRoutes : host.routeRoots.visible
    guard !activeRoutes.isEmpty else { return nil }
    var stack: [UInt32] = Array(activeRoutes)
    var seen = Set<UInt32>()
    while let id = stack.popLast() {
      guard seen.insert(id).inserted,
        snapshot.node(id) != nil,
        !snapshot.displayNone(id),
        !host.routeRoots.hides(id)
      else { continue }
      let kids = snapshot.children(id)
      if kids.count >= 2,
        let sNode = snapshot.node(kids[0]),
        let dNode = snapshot.node(kids[1]),
        !snapshot.displayNone(kids[0]),
        !snapshot.displayNone(kids[1]),
        sNode.width >= 160 && sNode.width <= 340,
        sNode.height >= 300,
        dNode.width >= 300,
        dNode.height >= 300,
        abs(sNode.y - dNode.y) < 4,
        dNode.x >= sNode.x + sNode.width - 4,
        let sideView = host.views[kids[0]],
        let detView = host.views[kids[1]]
      {
        return (kids[0], kids[1], sideView, detView, max(190, min(320, CGFloat(sNode.width))))
      }
      if host.views[id]?.isHidden != true {
        for child in kids { stack.append(child) }
      }
    }
    return nil
  }
}

@MainActor func macWindowSplit(for host: SessionView) -> MacWindowSplit {
  if let existing = host.sidebarSplitStorage as? MacWindowSplit { return existing }
  let created = MacWindowSplit()
  host.sidebarSplitStorage = created
  return created
}

@MainActor func syncMacWindowSplit(_ host: SessionView, _ snapshot: Snapshot) {
  macWindowSplit(for: host).sync(host, snapshot)
}

@MainActor func macWindowSplitOwnsSidebar(_ host: SessionView, _ view: NSView) -> Bool {
  (host.sidebarSplitStorage as? MacWindowSplit)?.ownsSidebar(view) ?? false
}

@MainActor func macWindowSplitOwnsDetail(_ host: SessionView, _ view: NSView) -> Bool {
  (host.sidebarSplitStorage as? MacWindowSplit)?.ownsDetail(view) ?? false
}

@MainActor func macWindowSplitHasHostedSidebar(_ host: SessionView) -> Bool {
  (host.sidebarSplitStorage as? MacWindowSplit)?.hasHostedSidebar ?? false
}
