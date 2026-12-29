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
  private var pending: (frame:WatchFrame, finish:CheckedContinuation<Void,Error>)?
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
      pending=nil
      do {try apply(next.frame,to:controller);next.finish.resume()}
      catch {next.finish.resume(throwing:error)}
      return
    }
    if latest != nil && !busy {post(.wake,from:controller)}
  }
  private func consumeBack() {
    guard queuedBack,!busy,let controller=stack.last?.controller else{return}
    queuedBack=false
    guard let target=latest?.back?.target else {fail("Native back has no admitted Exact target");return}
    post(.press(target),from:controller,returning:true)
  }
  private func fail(_ message:String) {
    terminal=true;clock?.cancel()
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
  private func show(_ frame:WatchFrame) async throws {
    guard let controller=stack.last?.controller else{throw WatchRefusal("Missing WatchKit controller.")}
    if same(stack.last?.frame,frame) || latest==nil {
      try apply(frame,to:controller);return
    }
    if stack.count>1,
       let index=stack.dropLast().lastIndex(where:{same($0.frame,frame)}) {
      try await withCheckedThrowingContinuation { continuation in
        pending=(frame,continuation)
        if index==0 {controller.popToRootController()} else {controller.pop()}
      }
      return
    }
    if frame.back==nil {
      if stack.count>1 {
        try await withCheckedThrowingContinuation {continuation in pending=(frame,continuation);controller.popToRootController()}
      } else {try apply(frame,to:controller)}
      return
    }
    // A temporary same-route screen (e.g. an options pane) is replaced by
    // another route instead of leaving a ghost page under the new destination.
    let previous=stack.count>1 ? stack[stack.count-2].frame : nil
    let current=stack.last?.frame
    if stack.count>1,previous?.route==current?.route,previous?.visit==current?.visit,
       current?.route != frame.route {
      try await withCheckedThrowingContinuation {continuation in
        pending=(frame,continuation);replacement=true;controller.pop()
      }
    } else {
      try await withCheckedThrowingContinuation {continuation in
        pending=(frame,continuation);controller.pushController(withName:"ExactWatchPage",context:self)
      }
    }
  }
}

@MainActor final class ExactWatchController: WKInterfaceController {
  @IBOutlet var table: WKInterfaceTable!
  @IBOutlet var status: WKInterfaceLabel!
  private var navigation: WatchNavigation!
  private var frame: WatchFrame?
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
  }
  override func awake(withContext context: Any?) {
    super.awake(withContext:context)
    let parent=context as? WatchNavigation
    navigation=parent ?? WatchNavigation()
    navigation.attach(self)
    if parent==nil {
      let screen=WKInterfaceDevice.current().screenBounds.size
      post(.size(WatchSize(width:Float(screen.width),height:Float(screen.height),font:17)))
    }
  }
  fileprivate func hideForTransition() {table.setHidden(true);status.setText("");status.setHidden(false)}
  fileprivate func fail(_ message: String) {
    #if EXACT_WATCH_TEST_RECEIPT && targetEnvironment(simulator)
    NSLog("Watch product refusal: %@", message)
    try? message.write(to:FileManager.default.temporaryDirectory.appendingPathComponent("watch-refusal.txt"),atomically:true,encoding:.utf8)
    #endif
    table.setHidden(true)
    status.setText("Unable to open this view. Reopen Wawona.")
    status.setHidden(false)
  }
  private func post(_ event:WatchEvent) {navigation.post(event,from:self)}

  override func table(_ table: WKInterfaceTable, didSelectRowAt rowIndex: Int) {
    (table.rowController(at:rowIndex) as? ExactActionRow)?.activate?()
  }

  fileprivate func render(_ next: WatchFrame,stockBack:Bool) throws {
    setTitle(next.title ?? "")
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
        row.group.setWidth(100)
        row.group.setHorizontalAlignment(.center)
        func configure(_ button: WKInterfaceButton, _ item: WatchItem) -> (() -> Void)? {
          guard let target = item.target else { return nil }
          let symbol = UIImage(systemName:item.icon)?.withConfiguration(UIImage.SymbolConfiguration(pointSize:16,weight:.semibold))
          // WatchKit owns the button and its interaction. Keep the SF image in the
          // button's own background rather than synthesizing glyphs.
          if let symbol {
            let color = watchSymbolInk(item.iconRole) ?? UIColor.white
            let painted = symbol.withTintColor(color, renderingMode:.alwaysOriginal)
            // WatchKit scales button background images to the button's bounds.
            // Pad the native SF symbol into the 44pt canvas to preserve optical size.
            UIGraphicsBeginImageContextWithOptions(CGSize(width:44,height:44),false,2)
            let scale = 19 / max(painted.size.width,painted.size.height)
            let width = painted.size.width*scale, height = painted.size.height*scale
            painted.draw(in:CGRect(x:(44-width)/2,y:(44-height)/2,width:width,height:height))
            let padded = UIGraphicsGetImageFromCurrentImageContext()
            UIGraphicsEndImageContext()
            button.setBackgroundImage(padded)
            button.setTitle("")
          } else { button.setTitle(item.title) }
          button.setAccessibilityLabel(item.name.isEmpty ? item.title : item.name)
          button.setEnabled(item.enabled)
          button.setHeight(44)
          button.setWidth(44)
          return { [weak self] in
            guard let self, self.frame?.ack.revision == next.ack.revision, item.enabled else { return }
            self.post(.press(target))
          }
        }
        row.activateFirst = configure(row.first,group[0])
        row.activateSecond = configure(row.second,group[1])
        continue
      }
      let name = item.name.isEmpty ? item.title : item.name
      if let target = item.target, let value = item.toggle, let row = native as? ExactSwitchRow {
        let font = UIFont.preferredFont(forTextStyle:.footnote)
        let title = NSAttributedString(string:item.title,attributes:[.font:font])
        row.toggle.setAttributedTitle(title)
        let width = WKInterfaceDevice.current().screenBounds.width - 64
        let framesetter = CTFramesetterCreateWithAttributedString(title)
        let measured = CTFramesetterSuggestFrameSizeWithConstraints(framesetter,CFRange(),nil,
          CGSize(width:width,height:.greatestFiniteMagnitude),nil)
        row.group.setBackgroundColor(.clear)
        row.group.setHeight(max(44,ceil(measured.height)+12))
        row.toggle.setHeight(max(44,ceil(measured.height)+12))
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
          attributes:[.font:UIFont.preferredFont(forTextStyle:.subheadline)]))
        row.icon.setImage(item.icon.isEmpty ? nil : UIImage(systemName:item.icon))
        row.icon.setHidden(item.icon.isEmpty)
        if let color = watchSymbolInk(item.iconRole) { row.icon.setTintColor(color) }
        else if let packed = item.iconTint {
          row.icon.setTintColor(UIColor(red:CGFloat((packed >> 24) & 255)/255,green:CGFloat((packed >> 16) & 255)/255,blue:CGFloat((packed >> 8) & 255)/255,alpha:CGFloat(packed & 255)/255))
        } else { row.icon.setTintColor(nil) }
        let textWidth = WKInterfaceDevice.current().screenBounds.width - (item.icon.isEmpty ? 20 : 42)
        let rowBody = NSAttributedString(string:display,attributes:[.font:UIFont.preferredFont(forTextStyle:.subheadline)])
        let framesetter = CTFramesetterCreateWithAttributedString(rowBody)
        let rowSize = CTFramesetterSuggestFrameSizeWithConstraints(framesetter,CFRange(),nil,
          CGSize(width:textWidth,height:.greatestFiniteMagnitude),nil)
        row.group.setHeight(item.navigationBack ? 44 : max(40,ceil(rowSize.height)+14))
        row.group.setBackgroundColor(item.navigationBack ? .clear : nil)
        row.label.setVerticalAlignment(.center)
        row.icon.setVerticalAlignment(.center)
        row.group.setAccessibilityLabel(name)
        row.group.setAccessibilityTraits(item.enabled ? [.button] : [.button,.notEnabled])
        row.group.setIsAccessibilityElement(true)
        row.label.setIsAccessibilityElement(false)
        row.icon.setIsAccessibilityElement(false)
        row.group.setAlpha(item.enabled ? 1 : 0.55)
        row.activate = { [weak self] in
          guard let self, item.enabled, !self.busy, !self.terminal,
                self.frame?.ack.revision == next.ack.revision else { return }
          if !item.options.isEmpty {
            let actions = item.options.filter(\.enabled).map { option in
              WKAlertAction(title:option.label,style:.default) { [weak self] in
                guard let self, self.frame?.ack.revision == next.ack.revision else { return }
                self.post(.control(target,option.value))
              }
            } + [WKAlertAction(title:"Cancel",style:.cancel,handler:{})]
            self.presentAlert(withTitle:name,message:nil,preferredStyle:.actionSheet,actions:actions)
          } else if item.isField {
            self.presentTextInputController(withSuggestions: nil, allowedInputMode: .plain) { [weak self] result in
              guard let self, let value = result?.first as? String,
                    self.frame?.ack.revision == next.ack.revision else { return }
              self.post(.text(target, value))
            }
          } else { self.post(.press(target)) }
        }
      } else if item.target == nil, let row = native as? ExactLabelRow {
        let font = UIFont.preferredFont(forTextStyle:.footnote)
        let body = NSAttributedString(string:item.title,attributes:[.font:font])
        row.label.setAttributedText(body)
        let width = WKInterfaceDevice.current().screenBounds.width - 18
        let framesetter = CTFramesetterCreateWithAttributedString(body)
        let measured = CTFramesetterSuggestFrameSizeWithConstraints(framesetter,CFRange(),nil,
          CGSize(width:width,height:.greatestFiniteMagnitude),nil)
        row.group.setHeight(max(26,ceil(measured.height)+12))
        row.label.setWidth(width)
        row.label.setVerticalAlignment(.center)
        row.label.setAccessibilityLabel(name)
      } else { throw WatchRefusal("Native row template mismatch at \(index).") }
    }
    frame = next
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
