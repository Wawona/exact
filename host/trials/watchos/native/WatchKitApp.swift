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
  @IBOutlet var group: WKInterfaceGroup!
  @IBOutlet var label: WKInterfaceLabel!
}

@MainActor final class ExactActionRow: NSObject {
  @IBOutlet var group: WKInterfaceGroup!
  @IBOutlet var label: WKInterfaceLabel!
  @IBOutlet var icon: WKInterfaceImage!
  var activate: (() -> Void)?
}

@MainActor final class ExactPairRow: NSObject {
  @IBOutlet var group: WKInterfaceGroup!
  @IBOutlet var first: WKInterfaceButton!
  @IBOutlet var second: WKInterfaceButton!
  @IBOutlet var firstContent:WKInterfaceGroup!
  @IBOutlet var secondContent:WKInterfaceGroup!
  @IBOutlet var firstImage:WKInterfaceImage!
  @IBOutlet var secondImage:WKInterfaceImage!
  @IBOutlet var firstLabel:WKInterfaceLabel!
  @IBOutlet var secondLabel:WKInterfaceLabel!
  var activateFirst: (() -> Void)?
  var activateSecond: (() -> Void)?
  @IBAction func pressedFirst() { activateFirst?() }
  @IBAction func pressedSecond() { activateSecond?() }
}

@MainActor final class ExactSwitchRow: NSObject {
  @IBOutlet var group: WKInterfaceGroup!
  @IBOutlet var toggle: WKInterfaceSwitch!
  var change: ((Bool) -> Void)?
  @IBAction func changed(_ value: Bool) { change?(value) }
}

// One actor-owned Exact session. This coordinator retains native view identity
// only, never product route/state. WatchKit's push/pop controls remain system UI.
@MainActor final class WatchNavigation {
  private let driver = WatchDriver(plan:Bundle.main.bundleURL.appendingPathComponent("watch.plan"),measure:measureText)
  private struct NativeEntry {
    weak var controller: ExactWatchController?
    var frame: WatchFrame?
  }
  private var stack = [NativeEntry]()
  private var pending: (frame:WatchFrame,depth:Int,finish:CheckedContinuation<Void,Error>)?
  private var transitionTimeout: Task<Void,Never>?
  private var replacement = false
  private var queuedBack = false
  private var clock: Task<Void,Never>?
  private(set) var busy = false
  private(set) var terminal = false
  private var latest: WatchFrame?
  private func same(_ a:WatchFrame?,_ b:WatchFrame)->Bool {
    guard let a else {return false}
    return a.route==b.route && a.visit==b.visit && a.back?.id==b.back?.id
  }
  func attach(_ controller:ExactWatchController) {
    stack.append(NativeEntry(controller:controller,frame:nil))
  }
  func isActive(_ controller:ExactWatchController)->Bool { stack.last?.controller === controller }
  func deactivate(_ controller:ExactWatchController) {
    if isActive(controller) {clock?.cancel()}
  }
  func appeared(_ controller:ExactWatchController) {
    guard !terminal, let i=stack.firstIndex(where:{$0.controller === controller}) else{return}
    if i<stack.count-1 {
      // WatchKit popped; the parent now really appeared. No guessed tap or
      // app-specific destination. The current Exact back target is authoritative.
      stack.removeSubrange((i+1)..<stack.count)
      if pending == nil {
        controller.hideForTransition()
        queuedBack=true
        if !busy {consumeBack()}
        return
      }
    }
    if replacement, pending != nil {
      replacement=false
      controller.pushController(withName:"ExactWatchPage",context:self)
      return
    }
    if let next=pending {
      if stack.count>next.depth {controller.pop();return}
      pending=nil;transitionTimeout?.cancel()
      guard stack.count==next.depth else{next.finish.resume(throwing:WatchRefusal("Native controller stack interrupted."));return}
      do {try apply(next.frame,to:controller);next.finish.resume()}
      catch {next.finish.resume(throwing:error)}
      return
    }
    if latest != nil && !busy && !controller.nativeInteractionPending {post(.wake,from:controller)}
  }
  private func consumeBack() {
    guard queuedBack,!busy,!terminal,let controller=stack.last?.controller else{return}
    queuedBack=false
    guard let target=latest?.back?.target else {fail("Native back has no admitted Exact target");return}
    post(.press(target),from:controller,returning:true)
  }
  private func fail(_ message:String) {
    terminal=true;clock?.cancel();transitionTimeout?.cancel()
    stack.last?.controller?.fail(message)
  }
  func post(_ event:WatchEvent,from controller:ExactWatchController,returning:Bool=false) {
    guard !busy,!terminal,isActive(controller) else{return}
    busy=true;clock?.cancel()
    Task { @MainActor [weak self] in
      guard let self else{return}
      defer {self.busy=false;self.consumeBack()}
      do {
        var next=try await self.driver.send(event)
        if next==nil && returning {throw WatchRefusal("Native back was not accepted.")}
        for _ in 0..<12 {
          guard let frame=next else{break}
          try await self.show(frame)
          next=try await self.driver.send(.shown(frame.ack))
        }
        guard next==nil else{throw WatchRefusal("Native scene acknowledgement limit exceeded.")}
        if let delay=await self.driver.deadline() {
          self.clock=Task { @MainActor [weak self] in
            try? await Task.sleep(for:.milliseconds(max(1,min(delay,60_000))))
            guard !Task.isCancelled,let self,let active=self.stack.last?.controller else{return}
            self.post(.wake,from:active)
          }
        }
      } catch {self.fail(String(describing:error))}
    }
  }
  private func apply(_ frame:WatchFrame,to controller:ExactWatchController) throws {
    guard isActive(controller) else{throw WatchRefusal("Inactive WatchKit controller.")}
    try controller.render(frame,stockBack:stack.count>1)
    stack[stack.count-1].frame=frame
    latest=frame
  }
  private func transition(_ frame:WatchFrame,depth:Int,_ perform:()->Void) async throws {
    try await withCheckedThrowingContinuation { continuation in
      pending=(frame,depth,continuation)
      transitionTimeout=Task { @MainActor [weak self] in
        try? await Task.sleep(for:.seconds(5))
        guard !Task.isCancelled,let self,let stale=self.pending else{return}
        self.pending=nil;self.replacement=false
        stale.finish.resume(throwing:WatchRefusal("Native navigation did not appear."))
      }
      perform()
    }
  }
  private func show(_ frame:WatchFrame) async throws {
    guard let controller=stack.last?.controller else{throw WatchRefusal("Missing WatchKit controller.")}
    if queuedBack {
      // A timer turn may finish just as the OS pops. Apply the admitted
      // revision without exposing ghost content; dispatch the new live Back
      // after acknowledgement. Do not replace the parent's native identity.
      guard frame.back != nil else{throw WatchRefusal("Concurrent native Back no longer admitted.")}
      try controller.render(frame,stockBack:false)
      controller.hideForTransition()
      latest=frame
      return
    }
    if same(stack.last?.frame,frame) || latest==nil {
      try apply(frame,to:controller);return
    }
    if stack.count>1,
       let index=stack.dropLast().lastIndex(where:{same($0.frame,frame)}) {
      try await transition(frame,depth:index+1) {
        if index==0 {controller.popToRootController()} else {controller.pop()}
      }
      return
    }
    if frame.back==nil {
      if stack.count>1 {
        try await transition(frame,depth:1){controller.popToRootController()}
      } else {try apply(frame,to:controller)}
      return
    }
    // A temporary same-route screen (e.g. an options pane) is replaced by
    // another route instead of leaving a ghost page under the new destination.
    let previous=stack.count>1 ? stack[stack.count-2].frame : nil
    let current=stack.last?.frame
    if stack.count>1,previous?.route==current?.route,previous?.visit==current?.visit,
       current?.route != frame.route {
      try await transition(frame,depth:stack.count){replacement=true;controller.pop()}
    } else {
      try await transition(frame,depth:stack.count+1){controller.pushController(withName:"ExactWatchPage",context:self)}
    }
  }
}

@MainActor final class ExactWatchController: WKInterfaceController {
  @IBOutlet var table: WKInterfaceTable!
  @IBOutlet var status: WKInterfaceLabel!
  // Dedicated native controller chrome content group, outside WKInterfaceTable.
  // Public WatchKit has no arbitrary system-bar item API.
  @IBOutlet var toolbarGroup: WKInterfaceGroup!
  @IBOutlet var toolbarSpacer: WKInterfaceGroup!
  @IBOutlet var toolbarLeading: WKInterfaceButton!
  @IBOutlet var toolbarTrailing: WKInterfaceButton!
  @IBOutlet var toolbarLeadingContent: WKInterfaceGroup!
  @IBOutlet var toolbarTrailingContent: WKInterfaceGroup!
  @IBOutlet var toolbarLeadingImage: WKInterfaceImage!
  @IBOutlet var toolbarTrailingImage: WKInterfaceImage!
  @IBOutlet var toolbarLeadingLabel: WKInterfaceLabel!
  @IBOutlet var toolbarTrailingLabel: WKInterfaceLabel!
  private var activateToolbarLeading: (() -> Void)?
  private var activateToolbarTrailing: (() -> Void)?
  @IBAction func pressedToolbarLeading() { activateToolbarLeading?() }
  @IBAction func pressedToolbarTrailing() { activateToolbarTrailing?() }
  private var navigation: WatchNavigation!
  private var frame: WatchFrame?
  fileprivate var nativeInteractionPending=false
  private var rowTypes = [String]()
  private var rowIDs = [UInt32]()
  private var busy:Bool {navigation.busy}
  private var terminal:Bool {navigation.terminal}
  override func didDeactivate() {
    super.didDeactivate()
    navigation?.deactivate(self)
  }
  override func didAppear() {
    super.didAppear()
    navigation?.appeared(self)
    applyStockContour(frame?.contourOwner)
  }
  override func awake(withContext context: Any?) {
    super.awake(withContext:context)
    hideToolbar()
    let parent=context as? WatchNavigation
    navigation=parent ?? WatchNavigation()
    navigation.attach(self)
    if parent==nil {
      let screen=WKInterfaceDevice.current().screenBounds.size
      let margins=systemMinimumLayoutMargins
      post(.size(WatchSize(width:Float(screen.width),height:Float(screen.height),font:Float(UIFont.preferredFont(forTextStyle:.body).pointSize),contentWidth:Float(contentFrame.width),leadingMargin:Float(margins.leading),trailingMargin:Float(margins.trailing),actionFont:Float(UIFont.preferredFont(forTextStyle:.subheadline).pointSize),captionFont:Float(UIFont.preferredFont(forTextStyle:.footnote).pointSize))))
    }
  }
  private func hideToolbar() {
    activateToolbarLeading=nil
    activateToolbarTrailing=nil
    toolbarLeading.setEnabled(false)
    toolbarTrailing.setEnabled(false)
    toolbarGroup.setHidden(true)
  }
  fileprivate func hideForTransition() {hideToolbar();table.setHidden(true);status.setText("");status.setHidden(false)}
  fileprivate func fail(_ message: String) {
    #if EXACT_WATCH_TEST_RECEIPT && targetEnvironment(simulator)
    NSLog("Watch product refusal: %@", message)
    try? message.write(to:FileManager.default.temporaryDirectory.appendingPathComponent("watch-refusal.txt"),atomically:true,encoding:.utf8)
    #endif
    hideToolbar()
    table.setHidden(true)
    status.setText("Unable to open this view. Reopen the app.")
    status.setHidden(false)
  }
  private func post(_ event:WatchEvent) {navigation.post(event,from:self)}
  private func activeTarget(_ previous:ExactSceneTarget,action:String)->ExactSceneTarget? {
    frame?.allItems.first(where:{$0.id==previous.node&&$0.generation==previous.generation&&$0.enabled&&$0.action==action})?.target
  }

  override func table(_ table: WKInterfaceTable, didSelectRowAt rowIndex: Int) {
    (table.rowController(at:rowIndex) as? ExactActionRow)?.activate?()
  }

  private func configureIconButton(_ button:WKInterfaceButton,_ content:WKInterfaceGroup,_ image:WKInterfaceImage,_ label:WKInterfaceLabel,_ item:WatchItem, next:WatchFrame, identifier:String?=nil)->(() -> Void)? {
    guard let target=item.target else{return nil}
    // A documented WatchKit grouped button presents a native image in
    // its content and independently paints its stock background.
    let symbol=UIImage(systemName:item.icon)?.withConfiguration(UIImage.SymbolConfiguration(pointSize:item.layout.symbolSize,weight:.semibold))
    image.setImage(symbol)
    image.setTintColor(watchRGBA(item.iconTint))
    image.setWidth(item.layout.symbolSize);image.setHeight(item.layout.symbolSize)
    image.setVerticalAlignment(.center)
    image.setHidden(symbol==nil)
    label.setText(symbol==nil ? item.title:"")
    label.setHidden(symbol != nil)
    image.setIsAccessibilityElement(false);label.setIsAccessibilityElement(false)
    button.setAccessibilityIdentifier(identifier)
    button.setAccessibilityLabel(item.name.isEmpty ? item.title : item.name)
    button.setEnabled(item.enabled)
    let fill=watchRGBA(item.background)
    content.setWidth(item.layout.buttonSize);content.setHeight(item.layout.buttonSize)
    content.setHorizontalAlignment(.center);content.setVerticalAlignment(.center)
    content.setBackgroundColor(fill);content.setCornerRadius(item.layout.buttonCornerRadius)
    button.setBackgroundColor(fill)
    button.setHeight(item.layout.buttonSize)
    button.setWidth(item.layout.buttonSize)
    return { [weak self] in
      guard let self, !self.busy, !self.terminal, self.frame?.ack.revision == next.ack.revision, item.enabled else { return }
      self.post(.press(target))
    }
  }

  private func applyToolbar(_ next: WatchFrame) throws {
    guard !next.toolbar.isEmpty else {hideToolbar();return}
    guard next.toolbar.count==2, let leading=next.toolbar.first, let trailing=next.toolbar.last,
          leading.layout.chromeFallback, trailing.layout.chromeFallback else {
      throw WatchRefusal("Invalid native toolbar projection.")
    }
    // All geometry, visibility and membership come from Rust. The group is a
    // real WatchKit controller item, never a table row or a second app state.
    let layout=leading.layout
    toolbarGroup.setWidth(layout.width)
    toolbarGroup.setHeight(layout.height)
    toolbarGroup.setContentInset(.zero)
    toolbarGroup.setBackgroundColor(.clear)
    toolbarGroup.setHorizontalAlignment(.center)
    toolbarGroup.setAccessibilityIdentifier("exact.watch.toolbar")
    toolbarGroup.setIsAccessibilityElement(false)
    toolbarSpacer.setWidth(layout.spacerWidth)
    toolbarSpacer.setIsAccessibilityElement(false)
    activateToolbarLeading=configureIconButton(toolbarLeading,toolbarLeadingContent,toolbarLeadingImage,toolbarLeadingLabel,leading,next:next,identifier:"exact.watch.toolbar.leading")
    activateToolbarTrailing=configureIconButton(toolbarTrailing,toolbarTrailingContent,toolbarTrailingImage,toolbarTrailingLabel,trailing,next:next,identifier:"exact.watch.toolbar.trailing")
    toolbarGroup.setHidden(false)
  }

  // Public WatchKit alone owns edge curving and scroll/Crown interaction.
  // Rust supplies the admitted list owner. No host geometry approximation.
  private func applyStockContour(_ owner: UInt32?) {
    if #available(watchOS 5.1, *) {
      let reducedMotion=WKAccessibilityIsReduceMotionEnabled()
      let enabled = owner != nil && !reducedMotion
      table.curvesAtTop = enabled
      table.curvesAtBottom = enabled
      #if EXACT_WATCH_TEST_RECEIPT && targetEnvironment(simulator)
      // Observe public native properties after the assignment; no test-only
      // policy switch, fake geometry or synthetic scroll event.
      let native:[String:Any] = [
        "owner":owner.map{NSNumber(value:$0) as Any} ?? NSNull(),
        "reduceMotion":reducedMotion,
        "curvesAtTop":table.curvesAtTop,
        "curvesAtBottom":table.curvesAtBottom,
        "sceneRevision":frame.map{NSNumber(value:$0.ack.revision) as Any} ?? NSNull(),
        "route":frame.map{NSNumber(value:$0.route) as Any} ?? NSNull()
      ]
      if let bytes=try? JSONSerialization.data(withJSONObject:native,options:[.sortedKeys]){
        try? bytes.write(to:FileManager.default.temporaryDirectory.appendingPathComponent("watch-native-contour.json"),options:.atomic)
      }
      #endif
    }
  }
  fileprivate func render(_ next: WatchFrame,stockBack:Bool) throws {
    setTitle(next.title ?? "")
    hideToolbar()
    // Suppress the body action only while the native controller stack actually
    // supplies Back. The underlying Exact target still owns the action.
    let rows = next.rows.compactMap { group -> [WatchItem]? in
      let visible=stockBack ? group.filter{!$0.navigationBack}:group
      return visible.isEmpty ? nil : visible
    }
    guard rows.count <= 128 else { throw WatchRefusal("WatchKit trial row limit exceeded.") }
    let types = rows.map { $0.count == 2 ? "pair" : ($0[0].toggle != nil ? "switch" : ($0[0].target == nil ? "label" : "action")) }
    let ids = rows.flatMap { $0.map(\.id) }
    // Avoid rebuilding the native table when only text or enabled state changes.
    if rowTypes != types || rowIDs != ids {
      table.setRowTypes(types)
      rowTypes = types
      rowIDs = ids
    }
    for (index, group) in rows.enumerated() {
      let item = group[0]
      let native = table.rowController(at:index)
      if group.count == 2, let row = native as? ExactPairRow {
        row.group.setWidth(item.layout.width)
        row.group.setHeight(item.layout.height)
        row.group.setContentInset(.zero)
        row.group.setBackgroundColor(.clear)
        row.group.setHorizontalAlignment(.center)
        row.activateFirst = configureIconButton(row.first,row.firstContent,row.firstImage,row.firstLabel,group[0],next:next)
        row.activateSecond = configureIconButton(row.second,row.secondContent,row.secondImage,row.secondLabel,group[1],next:next)
        continue
      }
      let name = item.name.isEmpty ? item.title : item.name
      if let target = item.target, let value = item.toggle, let row = native as? ExactSwitchRow {
        let font = UIFont.preferredFont(forTextStyle:item.layout.font=="footnote" ? .footnote : .subheadline)
        let title = NSAttributedString(string:item.title,attributes:[.font:font])
        row.toggle.setAttributedTitle(title)
        row.group.setBackgroundColor(.clear)
        row.group.setWidth(item.layout.width)
        row.group.setHorizontalAlignment(.center)
        row.group.setHeight(item.layout.height)
        row.toggle.setHeight(item.layout.height)
        row.toggle.setOn(value)
        row.toggle.setEnabled(item.enabled)
        row.change = { [weak self] value in
          guard let self, self.frame?.ack.revision == next.ack.revision else { return }
          self.post(.control(target,value ? "true" : "false"))
        }
      } else if let target = item.target, let row = native as? ExactActionRow {
        // Native chrome back uses a concise visual label. Keep the exact action
        // accessible name and live scene target; never introduce a second route.
        let display = item.navigationBack ? "Back" : (item.isField && item.title.isEmpty ? name : item.title)
        row.label.setAttributedText(NSAttributedString(string:display,
          attributes:[.font:UIFont.preferredFont(forTextStyle:item.layout.font=="footnote" ? .footnote : .subheadline)]))
        row.icon.setImage(item.icon.isEmpty ? nil : UIImage(systemName:item.icon))
        row.icon.setHidden(item.icon.isEmpty)
        row.icon.setTintColor(watchRGBA(item.iconTint))
        row.group.setWidth(item.layout.width)
        row.group.setHorizontalAlignment(.center)
        row.group.setHeight(item.layout.height)
        row.group.setBackgroundColor(item.navigationBack ? .clear : watchRGBA(item.background))
        row.label.setVerticalAlignment(.center)
        row.icon.setVerticalAlignment(.center)
        row.group.setAccessibilityLabel(name)
        var traits:UIAccessibilityTraits=item.enabled ? [.button] : [.button,.notEnabled]
        if item.selected { traits.insert(.selected) }
        row.group.setAccessibilityTraits(traits)
        row.group.setIsAccessibilityElement(true)
        row.label.setIsAccessibilityElement(false)
        row.icon.setIsAccessibilityElement(false)
        row.group.setAlpha(item.enabled ? 1 : 0.55)
        row.activate = { [weak self] in
          guard let self, item.enabled, !self.busy, !self.terminal,
                self.frame?.ack.revision == next.ack.revision else { return }
          if !item.options.isEmpty {
            self.nativeInteractionPending=true
            let actions = item.options.filter(\.enabled).map { option in
              WKAlertAction(title:option.label,style:.default) { [weak self] in
                guard let self else{return}
                self.nativeInteractionPending=false
                guard let live=self.activeTarget(target,action:item.action) else{return}
                self.post(.control(live,option.value))
              }
            } + [WKAlertAction(title:"Cancel",style:.cancel,handler:{[weak self] in self?.nativeInteractionPending=false})]
            self.presentAlert(withTitle:name,message:nil,preferredStyle:.actionSheet,actions:actions)
          } else if item.isField {
            self.nativeInteractionPending=true
            self.presentTextInputController(withSuggestions: nil, allowedInputMode: .plain) { [weak self] result in
              guard let self else{return}
              self.nativeInteractionPending=false
              guard let value=result?.first as? String,let live=self.activeTarget(target,action:"text") else{return}
              self.post(.text(live,value))
            }
          } else { self.post(.press(target)) }
        }
      } else if item.target == nil, let row = native as? ExactLabelRow {
        let font = UIFont.preferredFont(forTextStyle:item.layout.font=="footnote" ? .footnote : .subheadline)
        let body = NSAttributedString(string:item.title,attributes:[.font:font])
        row.label.setAttributedText(body)
        row.group.setWidth(item.layout.width)
        row.group.setHorizontalAlignment(.center)
        row.group.setHeight(item.layout.height)
        row.label.setWidth(item.layout.textWidth)
        row.label.setVerticalAlignment(.center)
        row.label.setAccessibilityLabel(name)
      } else { throw WatchRefusal("Native row template mismatch at \(index).") }
    }
    frame = next
    applyStockContour(next.contourOwner)
    try applyToolbar(next)
    status.setHidden(true)
    table.setHidden(false)
  }
}

final class ExactWatchDelegate: NSObject, WKApplicationDelegate {}
@main struct ExactWatchKitMain {
  static func main() {
    WKApplicationMain(CommandLine.argc, CommandLine.unsafeArgv, NSStringFromClass(ExactWatchDelegate.self))
  }
}
