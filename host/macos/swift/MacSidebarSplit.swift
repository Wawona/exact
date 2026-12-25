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
  var onDividerResize: ((CGFloat, Bool) -> Void)?

  init(sidebar: NSView, detail: NSView, minWidth: CGFloat = 180, maxWidth: CGFloat = 320) {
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
    // Sidebar holds its user-chosen width during window resize while remaining
    // freely draggable; detail absorbs window width changes (never locks win to min+max).
    sidebarItem.holdingPriority = NSLayoutConstraint.Priority(260)
    detailItem = NSSplitViewItem(viewController: detailVC)
    detailItem.minimumThickness = 320
    detailItem.holdingPriority = .defaultLow
    super.init(nibName: nil, bundle: nil)
    splitView.isVertical = true
    splitView.dividerStyle = .thin
    addSplitViewItem(sidebarItem)
    addSplitViewItem(detailItem)
  }

  override func splitViewDidResizeSubviews(_ notification: Notification) {
    super.splitViewDidResizeSubviews(notification)
    guard view.window != nil else { return }
    let w = sidebarItem.viewController.view.bounds.width
    onDividerResize?(w, sidebarItem.isCollapsed)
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

/// Non-interactive tracking overlay attached to sidebar section disclosure
/// headers so the trailing chevron uses native AppKit Finder paint
/// (`chevron.down` / `chevron.right`, template-tinted `.secondaryLabelColor`),
/// stays hidden when idle (matching Finder), and appears on pointer hover or
/// keyboard focus for BOTH expanded and collapsed groups without shifting
/// layout or stealing clicks from the full header hit target.
@MainActor
final class MacDisclosureHoverView: NSView {
  weak var glyph: NSView?
  weak var header: NSView?
  private let chevronView = NSImageView()
  private var tracking: NSTrackingArea?
  private var isHovering = false
  private var isCollapsed = false

  private static let symbolConfig = NSImage.SymbolConfiguration(pointSize: 9.5, weight: .bold)

  override init(frame frameRect: NSRect) {
    super.init(frame: frameRect)
    chevronView.imageScaling = .scaleNone
    chevronView.imageAlignment = .alignCenter
    chevronView.contentTintColor = .secondaryLabelColor
    chevronView.alphaValue = 0.0
    addSubview(chevronView)
  }

  required init?(coder: NSCoder) {
    fatalError("init(coder:) has not been implemented")
  }

  override func hitTest(_ point: NSPoint) -> NSView? { nil }

  func configure(glyph: NSView, header: NSView, collapsed: Bool) {
    if let old = self.glyph, old !== glyph {
      old.alphaValue = 1.0
    }
    self.glyph = glyph
    self.header = header
    // Suppress the stretched contract SceneImageView so the native AppKit
    // chevron owns painting exclusively.
    glyph.alphaValue = 0.0
    let name = collapsed ? "chevron.right" : "chevron.down"
    if self.isCollapsed != collapsed || chevronView.image == nil {
      self.isCollapsed = collapsed
      if let img = NSImage(systemSymbolName: name, accessibilityDescription: nil)?
        .withSymbolConfiguration(Self.symbolConfig)
      {
        img.isTemplate = true
        chevronView.image = img
      }
    }
    layoutChevron()
    syncVisibility()
  }

  private func layoutChevron() {
    guard let glyph else { return }
    chevronView.frame = convert(glyph.bounds, from: glyph)
  }

  override func layout() {
    super.layout()
    layoutChevron()
  }

  override func viewDidMoveToWindow() {
    super.viewDidMoveToWindow()
    if window == nil {
      isHovering = false
    } else {
      refreshHoverFromCursor()
    }
    syncVisibility()
  }

  override func updateTrackingAreas() {
    super.updateTrackingAreas()
    if let tracking { removeTrackingArea(tracking) }
    let area = NSTrackingArea(
      rect: bounds,
      options: [.mouseEnteredAndExited, .mouseMoved, .activeAlways, .inVisibleRect],
      owner: self,
      userInfo: nil)
    addTrackingArea(area)
    tracking = area
    refreshHoverFromCursor()
    syncVisibility()
  }

  private func refreshHoverFromCursor() {
    guard let window else {
      isHovering = false
      return
    }
    let loc = convert(window.mouseLocationOutsideOfEventStream, from: nil)
    isHovering = bounds.contains(loc)
  }

  override func mouseEntered(with event: NSEvent) {
    isHovering = true
    syncVisibility()
  }

  override func mouseMoved(with event: NSEvent) {
    let loc = convert(event.locationInWindow, from: nil)
    let inside = bounds.contains(loc)
    if inside != isHovering {
      isHovering = inside
      syncVisibility()
    }
  }

  override func mouseExited(with event: NSEvent) {
    isHovering = false
    syncVisibility()
  }

  func syncVisibility() {
    if let glyph {
      if glyph.alphaValue != 0.0 { glyph.alphaValue = 0.0 }
      layoutChevron()
    }
    let focused: Bool = {
      guard let window, let header else { return false }
      if window.firstResponder === header { return true }
      if let view = window.firstResponder as? NSView {
        return view.isDescendant(of: header)
      }
      return false
    }()
    let targetAlpha: CGFloat = (isHovering || focused) ? 1.0 : 0.0
    if abs(chevronView.alphaValue - targetAlpha) > 0.01 {
      chevronView.alphaValue = targetAlpha
    }
  }
}

/// Keeps the hosted sidebar subtree strictly fitted within the live
/// `NSSplitViewItem` width (180-320pt) so search fields, rows, icons, and
/// trailing badges never overflow past the divider or clip horizontally.
@MainActor
final class MacSidebarContainerView: NSView {
  weak var hosted: NSView?
  var engineWidth: CGFloat = 216

  override func layout() {
    super.layout()
    guard let hosted else { return }
    hosted.clipsToBounds = true
    let w = max(0, bounds.width)
    guard w > 1 else { return }
    fitSubtree(hosted, width: w, depth: 0)
    attachDisclosureHover(hosted, depth: 0)
  }

  private static func disclosureDirection(for view: NSView) -> Bool? {
    func check(_ v: NSView) -> Bool? {
      if let scene = v as? SceneImageView {
        let s = scene.symbolSource.hasPrefix("sf/")
          ? String(scene.symbolSource.dropFirst(3))
          : scene.symbolSource
        if s == "chevron.down" { return false }
        if s == "chevron.forward" || s == "chevron.right" { return true }
      }
      return nil
    }
    if let direct = check(view) { return direct }
    for sub in view.subviews {
      if let found = check(sub) { return found }
    }
    return nil
  }

  private func attachDisclosureHover(_ parent: NSView, depth: Int) {
    guard depth < 14 else { return }
    if let scroll = parent as? NSScrollView, let doc = scroll.documentView {
      attachDisclosureHover(doc, depth: depth + 1)
      return
    }
    // Detect compact section headers carrying a single trailing disclosure chevron.
    if parent.bounds.width >= 120 && parent.bounds.height > 12 && parent.bounds.height <= 36 {
      var existingTracker: MacDisclosureHoverView?
      var trailingGlyph: NSView?
      var trailingCollapsed = false
      var foundMultiple = false
      for child in parent.subviews {
        if let tracker = child as? MacDisclosureHoverView {
          existingTracker = tracker
          continue
        }
        if child.bounds.width <= 18 && child.bounds.height <= 18
          && child.frame.midX > parent.bounds.width * 0.65,
          let collapsed = Self.disclosureDirection(for: child)
        {
          if trailingGlyph != nil { foundMultiple = true; break }
          trailingGlyph = child
          trailingCollapsed = collapsed
        }
      }
      if !foundMultiple, let glyph = trailingGlyph {
        let tracker = existingTracker ?? {
          let t = MacDisclosureHoverView(frame: parent.bounds)
          t.autoresizingMask = [.width, .height]
          parent.addSubview(t)
          return t
        }()
        if tracker.frame != parent.bounds { tracker.frame = parent.bounds }
        tracker.configure(glyph: glyph, header: parent, collapsed: trailingCollapsed)
        return
      }
    }
    for child in parent.subviews where !(child is MacDisclosureHoverView) {
      attachDisclosureHover(child, depth: depth + 1)
    }
  }

  private func fitSubtree(_ parent: NSView, width w: CGFloat, depth: Int) {
    guard depth < 12 else { return }
    for child in parent.subviews {
      if let sf = child as? NSSearchField {
        let inset: CGFloat = 10
        let fw = max(0, w - inset * 2)
        if abs(sf.frame.width - fw) > 0.5 || abs(sf.frame.origin.x - inset) > 0.5 {
          sf.frame = NSRect(x: inset, y: sf.frame.origin.y, width: fw, height: sf.frame.height)
        }
        continue
      }
      if let scroll = child as? NSScrollView {
        if scroll.frame.origin.x <= 1, abs(scroll.frame.width - w) > 0.5 {
          scroll.frame = NSRect(x: 0, y: scroll.frame.origin.y, width: w, height: scroll.frame.height)
        }
        if let doc = scroll.documentView, abs(doc.frame.width - scroll.contentSize.width) > 0.5 {
          doc.frame = NSRect(x: 0, y: doc.frame.origin.y, width: scroll.contentSize.width, height: doc.frame.height)
        }
        continue
      }
      let looksFullWidth =
        child.frame.origin.x <= 1
        && (child.frame.maxX > w + 0.5
          || abs(child.frame.width - engineWidth) < 24
          || abs(child.frame.width - w) > 0.5 && child.frame.width >= 150)
      if looksFullWidth {
        child.frame = NSRect(x: 0, y: child.frame.origin.y, width: w, height: child.frame.height)
      }
      if !(child is NSControl) {
        child.clipsToBounds = true
        fitSubtree(child, width: w, depth: depth + 1)
      }
    }
  }
}

/// Promotes a wide Contract split sidebar column into a genuine AppKit
/// `NSSplitViewController` sidebar (`NSSplitViewItem(sidebarWithViewController:)`,
/// full-height Liquid Glass vibrancy behind the titlebar, `.toggleSidebar`, and
/// `.sidebarTrackingSeparator`). Zero product-specific names.
@MainActor
final class MacWindowSplit {
  private static let widthPrefKey = "Exact.sidebarPreferredWidth"
  private static let minSidebarWidth: CGFloat = 180
  private static let maxSidebarWidth: CGFloat = 320

  private(set) var controller: MacSidebarSplitController?
  private let sidebarHost = MacSidebarContainerView()
  private let detailHost = NSView()
  private(set) var sidebarNodeId: UInt32?
  private(set) var detailNodeId: UInt32?
  private(set) weak var hostedSidebar: NSView?
  private(set) weak var hostedDetail: NSView?
  private weak var savedSidebarParent: NSView?
  private var sidebarPins: [NSLayoutConstraint] = []
  private var detailPins: [NSLayoutConstraint] = []
  private var detailLeading: NSLayoutConstraint?
  private var engineSideWidth: CGFloat = 216
  private var preferredSidebarWidth: CGFloat = 216
  private var lastUserCollapsed = false
  private var lastVisible = false
  private var pendingInstall = false
  private var isInstalling = false
  private var dividerSettled = false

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
    // Only re-attach when the sidebar view identity changes or we are returning
    // from a non-split route. NEVER re-run just because the user collapsed the sidebar.
    guard !pendingInstall, hostedSidebar !== sideView else { return }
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
  }

  private func clampedWidth(_ w: CGFloat) -> CGFloat {
    max(Self.minSidebarWidth, min(Self.maxSidebarWidth, w))
  }

  private func installAndAttach(
    host: SessionView, win: ExactWindow, sideId: UInt32, detId: UInt32,
    sideView: NSView, detView: NSView, sideWidth: CGFloat
  ) {
    guard !isInstalling else { return }
    isInstalling = true
    defer { isInstalling = false }
    let savedPref = UserDefaults.standard.double(forKey: Self.widthPrefKey)
    if savedPref >= Double(Self.minSidebarWidth) && savedPref <= Double(Self.maxSidebarWidth) {
      preferredSidebarWidth = CGFloat(savedPref)
    } else {
      preferredSidebarWidth = clampedWidth(sideWidth)
    }
    engineSideWidth = sideWidth
    sidebarHost.engineWidth = sideWidth
    if controller == nil {
      // Preserve the window's existing outer frame; never fight user resizing.
      let existingSize = win.contentLayoutRect.size
      let targetSize = NSSize(
        width: max(420, existingSize.width),
        height: max(400, existingSize.height))
      sidebarHost.wantsLayer = true
      sidebarHost.layer?.backgroundColor = nil
      detailHost.wantsLayer = true
      detailHost.clipsToBounds = true
      let ctrl = MacSidebarSplitController(
        sidebar: sidebarHost, detail: detailHost,
        minWidth: Self.minSidebarWidth, maxWidth: Self.maxSidebarWidth)
      host.removeFromSuperview()
      host.translatesAutoresizingMaskIntoConstraints = false
      detailHost.addSubview(host)
      let leading = host.leadingAnchor.constraint(equalTo: detailHost.leadingAnchor, constant: -engineSideWidth)
      detailLeading = leading
      detailPins = [
        leading,
        host.trailingAnchor.constraint(equalTo: detailHost.trailingAnchor),
        host.topAnchor.constraint(equalTo: detailHost.safeAreaLayoutGuide.topAnchor),
        host.bottomAnchor.constraint(equalTo: detailHost.bottomAnchor),
      ]
      NSLayoutConstraint.activate(detailPins)
      ctrl.onDividerResize = { [weak self] width, collapsed in
        guard let self, self.dividerSettled, !self.isInstalling, self.lastVisible else { return }
        if !collapsed && width >= Self.minSidebarWidth && width <= Self.maxSidebarWidth {
          self.preferredSidebarWidth = width
          UserDefaults.standard.set(Double(width), forKey: Self.widthPrefKey)
        }
        self.lastUserCollapsed = collapsed
        self.sidebarHost.needsLayout = true
      }
      ctrl.view.autoresizingMask = [.width, .height]
      ctrl.view.frame = NSRect(origin: .zero, size: targetSize)
      let frameBefore = win.frame
      win.contentViewController = ctrl
      if !win.styleMask.contains(.fullSizeContentView) {
        win.styleMask.insert(.fullSizeContentView)
      }
      win.titlebarAppearsTransparent = true
      win.titleVisibility = .visible
      win.toolbarStyle = .unified
      win.contentMinSize = NSSize(width: 420, height: 400)
      win.setFrame(frameBefore, display: true)
      ctrl.view.layoutSubtreeIfNeeded()
      ctrl.splitView.adjustSubviews()
      if existingSize.width < Self.minSidebarWidth + 320 {
        ctrl.sidebarItem.isCollapsed = true
        lastUserCollapsed = true
      } else {
        ctrl.sidebarItem.isCollapsed = false
        lastUserCollapsed = false
        ctrl.splitView.setPosition(preferredSidebarWidth, ofDividerAt: 0)
      }
      controller = ctrl
      DispatchQueue.main.async { [weak self, weak win, weak ctrl] in
        guard let self, let win, let ctrl else { return }
        // NSSplitViewController can clamp the window width during contentViewController
        // installation (sidebar.max + detail.min). Restore the pre-install frame once.
        if !self.dividerSettled && abs(win.frame.width - frameBefore.width) > 1 {
          win.setFrame(frameBefore, display: true)
        }
        if !self.lastUserCollapsed {
          ctrl.splitView.setPosition(self.preferredSidebarWidth, ofDividerAt: 0)
        }
        self.sidebarHost.needsLayout = true
        self.sidebarHost.layoutSubtreeIfNeeded()
        self.dividerSettled = true
      }
    }
    guard let controller else { return }
    if detailLeading?.constant != -engineSideWidth {
      detailLeading?.constant = -engineSideWidth
    }
    if hostedSidebar !== sideView {
      restoreSidebar()
      savedSidebarParent = sideView.superview
      sideView.removeFromSuperview()
      sideView.translatesAutoresizingMaskIntoConstraints = false
      sideView.wantsLayer = true
      sideView.layer?.backgroundColor = nil
      sideView.clipsToBounds = true
      sidebarHost.addSubview(sideView)
      sidebarHost.hosted = sideView
      sidebarPins = [
        sideView.leadingAnchor.constraint(equalTo: sidebarHost.leadingAnchor),
        sideView.trailingAnchor.constraint(equalTo: sidebarHost.trailingAnchor),
        sideView.topAnchor.constraint(equalTo: sidebarHost.safeAreaLayoutGuide.topAnchor),
        sideView.bottomAnchor.constraint(equalTo: sidebarHost.bottomAnchor),
      ]
      NSLayoutConstraint.activate(sidebarPins)
      hostedSidebar = sideView
      sidebarNodeId = sideId
      sidebarHost.needsLayout = true
    }
    hostedDetail = detView
    detailNodeId = detId
    let wasVisible = lastVisible
    lastVisible = true
    if !wasVisible {
      controller.sidebarItem.isCollapsed = lastUserCollapsed
      if !lastUserCollapsed {
        controller.splitView.setPosition(preferredSidebarWidth, ofDividerAt: 0)
      }
      syncMacToolbarForSplit(host)
    }
  }

  private func restoreSidebar() {
    NSLayoutConstraint.deactivate(sidebarPins)
    sidebarPins.removeAll()
    sidebarHost.hosted = nil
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
    // Remember user's sidebar state & width without resizing the outer NSWindow.
    if let controller, lastVisible {
      lastUserCollapsed = controller.sidebarItem.isCollapsed
    }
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
