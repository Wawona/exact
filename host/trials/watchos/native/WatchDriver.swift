// Only value snapshots cross from the live session into WatchKit.
import Foundation

struct WatchSize: Equatable, Sendable {
  let width, height, font: Float
}

enum WatchEvent: Sendable {
  case size(WatchSize)
  case press(ExactSceneTarget)
  case text(ExactSceneTarget, String)
  case shown(ExactSceneAcknowledgement)
  case wake
  case control(ExactSceneTarget,String)
}

struct WatchItem: Identifiable, Sendable {
  let id: UInt32
  let frame: CGRect
  var title: String
  let name: String
  let font: CGFloat
  let target: ExactSceneTarget?
  let isField: Bool
  let enabled: Bool
  let hidden: Bool
  var icon: String = ""
  var iconTint: UInt32? = nil
  var iconRole: UInt32 = 0
  var iconOnly: Bool = false
  var parent: Int64 = -1
  var selected: Bool = false
  var toggle: Bool? = nil
  var options: [WatchOption] = []
}

struct WatchOption: Sendable { let label,value: String; let enabled: Bool }

struct WatchFrame: Sendable {
  let items: [WatchItem]
  let ack: ExactSceneAcknowledgement
  var title: String? = nil
}

struct WatchRefusal: Error, CustomStringConvertible {
  let description: String
  init(_ message: String) { description = message }
}

private func string(_ read: (UnsafeMutablePointer<Int>) -> UnsafePointer<UInt8>?) -> String {
  var length = 0
  let bytes = read(&length)
  return String(decoding: UnsafeBufferPointer(start: bytes, count: length), as: UTF8.self)
}

actor WatchDriver {
  private let plan: URL
  private let measure: ExactMeasure
  private var session: Session?

  init(plan: URL, measure: @escaping ExactMeasure) {
    self.plan = plan
    self.measure = measure
  }

  func deadline() -> Double? { session?.deadline() }

  func send(_ event: WatchEvent) throws -> WatchFrame? {
    if let session { return try session.send(event) }
    guard case .size(let size) = event else {
      throw WatchRefusal("Supply the watch viewport before input.")
    }
    let opened = try Session(data: Data(contentsOf: plan), ibc: try? Data(contentsOf: plan.deletingLastPathComponent().appendingPathComponent("app.ibc")), size: size, measure: measure)
    guard let frame = try opened.take() else {
      throw WatchRefusal("Missing initial scene. Supply a compiled entry with a root view.")
    }
    session = opened
    return frame
  }
}

private final class Session {
  private let raw: UnsafeMutableRawPointer
  private let snapshot: UnsafeMutableRawPointer
  private var size: WatchSize
  private var carrier: UnsafeMutableRawPointer?
  private let start = ProcessInfo.processInfo.systemUptime
  private var elapsed: Double { (ProcessInfo.processInfo.systemUptime - start) * 1000 }
  func deadline() -> Double? {
    let wait = exact_watch_deadline(raw,elapsed)
    return wait < 0 ? nil : wait
  }
  private var searches = Set<UInt32>()
  private var buttons = Set<UInt32>()
  private var controls = Set<UInt32>()

  init(data: Data, ibc: Data?, size: WatchSize, measure: ExactMeasure) throws {
    let links = exact_links_create()
    exact_links_router(links)
    exact_links_list_seek(links)
    guard
      let handle = data.withUnsafeBytes({
        exact_session_create(
          $0.bindMemory(to: UInt8.self).baseAddress, $0.count, 1,
          size.width, size.height, size.font, measure, links)
      })
    else { throw WatchRefusal("Cannot open watch session. Check the compiled entry.") }
    raw = handle
    snapshot = exact_snapshot_create()
    self.size = size
    let error = string { exact_session_error(handle, $0) }
    if !error.isEmpty { throw WatchRefusal(error) }
    if let ibc {
      carrier = data.withUnsafeBytes { plan in
        ibc.withUnsafeBytes { code in
          exact_ibex_carrier_create(plan.bindMemory(to: UInt8.self).baseAddress, plan.count,
            code.bindMemory(to: UInt8.self).baseAddress, code.count)
        }
      }
      guard let carrier else { throw WatchRefusal("Could not create Ibex carrier") }
      let error = string { exact_ibex_carrier_error(carrier, $0) }
      if !error.isEmpty { throw WatchRefusal(error) }
      guard exact_watch_select_dialogs(raw) else { throw WatchRefusal(string { exact_session_error(raw,$0) }) }
    }
  }

  deinit {
    if let carrier { exact_ibex_carrier_free(carrier) }
    exact_snapshot_free(snapshot)
    exact_session_free(raw)
  }

  func send(_ event: WatchEvent) throws -> WatchFrame? {
    let accepted: Bool
    switch event {
    case .size(let next):
      guard next != size else { return nil }
      accepted = exact_session_resize(raw, next.width, next.height, next.font)
      size = next
    case .press(var target):
      guard buttons.contains(target.node), exact_snapshot_accepts_target(snapshot, target.node, target.generation) else {
        return nil
      }
      accepted = exact_session_press(raw, &target) && exact_session_run(raw)
    case .text(var target, let value):
      guard searches.contains(target.node), exact_snapshot_accepts_target(snapshot, target.node, target.generation) else { return nil }
      accepted = value.utf8CString.withUnsafeBufferPointer { bytes in
        bytes.baseAddress!.withMemoryRebound(to: UInt8.self, capacity: bytes.count) {
          exact_session_text(raw, &target, $0, bytes.count - 1)
        }
      } && exact_session_run(raw)
    case .shown(var ack):
      accepted = carrier != nil ? exact_watch_acknowledge(raw,&ack) : exact_session_acknowledge(raw,&ack)
    case .wake:
      accepted = exact_watch_wake(raw,elapsed)
    case .control(var target, let value):
      guard controls.contains(target.node), exact_snapshot_accepts_target(snapshot,target.node,target.generation) else { return nil }
      let posted = [SceneNativeEvent.controlinput, .controlchange].filter { event in
        value.utf8CString.withUnsafeBufferPointer { bytes in
          bytes.baseAddress!.withMemoryRebound(to:UInt8.self,capacity:bytes.count) {
            exact_session_native(raw,&target,event.rawValue,0,$0,bytes.count-1)
          }
        }
      }.count
      guard posted > 0 else { return nil }
      accepted = (0..<posted).allSatisfy { _ in exact_session_run(raw) }
    }
    guard accepted else {
      let error = string { exact_session_error(raw, $0) }
      throw WatchRefusal(error.isEmpty ? "Watch turn refused. Reopen the app." : error)
    }
    if let carrier {
      for _ in 0..<8 {
        guard exact_ibex_carrier_pump_session(raw, carrier) else { break }
        guard exact_session_run(raw) else { throw WatchRefusal(string { exact_session_error(raw, $0) }) }
      }
    }
    return try take()
  }

  func take() throws -> WatchFrame? {
    guard let revision = exact_session_take(raw) else { return nil }
    defer { exact_revision_release(revision) }
    guard exact_snapshot_apply(snapshot, revision) else {
      throw WatchRefusal(string { exact_snapshot_error(snapshot, $0) })
    }
    let header = exact_snapshot_header(snapshot).pointee
    let ack = ExactSceneAcknowledgement(
      session: header.session, revision: header.revision,
      generation: header.generation)
    var count = 0
    let all = exact_snapshot_all(snapshot, &count)
    if carrier != nil {
      return try projectProduct(Array(UnsafeBufferPointer(start: all, count: count)), ack)
    }
    let supported = [SceneTable.text, .font, .label].reduce(UInt64(0)) { $0 | (1 << $1.rawValue) }
    let fieldHintsBit = UInt64(1) << SceneTable.fieldhints.rawValue
    searches.removeAll()
    self.buttons.removeAll()
    var admittedSearches = Set<UInt32>()
    var origins: [UInt32: CGPoint] = [:]
    var buttons = Set<UInt32>()
    var items = [WatchItem]()
    for id in UnsafeBufferPointer(start: all, count: count) {
      let node = exact_snapshot_node(snapshot, id).pointee
      let allowed = supported | (node.kind == SceneKind.field.rawValue ? fieldHintsBit : 0)
      guard exact_snapshot_node_table_mask(snapshot, id) & ~allowed == 0 else {
        throw WatchRefusal("Use unstyled text and buttons in the watch trial (node \(id)).")
      }
      let parent = UInt32(exactly: exact_snapshot_parent(snapshot, id))
      let origin = parent.flatMap { origins[$0] } ?? .zero
      let frame = node.frame.offsetBy(dx: origin.x, dy: origin.y)
      origins[id] = frame.origin
      let title: String
      let target: ExactSceneTarget?
      var isField = false
      switch SceneKind(rawValue: node.kind) {
      case .box where node.flags & SceneFlag.pressable == 0:
        continue
      case .text where node.flags & SceneFlag.pressable == 0:
        if let parent, buttons.contains(parent) { continue }
        title = string { exact_snapshot_text(snapshot, id, $0) }
        target = nil
      case .button where node.flags & SceneFlag.pressable != 0:
        // Native buttons consume their text child even when its layout box is empty.
        buttons.insert(id)
        var length = 0
        let children = exact_snapshot_children(snapshot, id, &length)
        guard length == 1, let child = children?.pointee,
          exact_snapshot_node(snapshot, child).pointee.kind == SceneKind.text.rawValue
        else { throw WatchRefusal("Use one text child for watch button \(id).") }
        title = string { exact_snapshot_text(snapshot, child, $0) }
        target = ExactSceneTarget(revision: header.revision, node: id, generation: node.generation)
      case .field:
        // A generic editable node is not proof that a search field is safe to expose.
        guard node.flags & SceneFlag.editable != 0,
          node.flags & (SceneFlag.fieldReadonly | SceneFlag.fieldMultiline
            | SceneFlag.fieldChange | SceneFlag.fieldSubmit | SceneFlag.fieldKey
            | SceneFlag.fieldFocus | SceneFlag.fieldBlur) == 0,
          (node.flags & SceneFlag.fieldPolicy == 0 || node.flags & SceneFlag.fieldInput != 0),
          let rawHints = exact_snapshot_row(snapshot, UInt32(SceneTable.fieldhints.rawValue), UInt64(id))
        else { throw WatchRefusal("Unsupported watch field policy (node \(id), flags \(node.flags), typed row \(exact_snapshot_row(snapshot, UInt32(SceneTable.fieldhints.rawValue), UInt64(id)) != nil)).") }
        let hints = rawHints.assumingMemoryBound(to: ExactSceneFieldHints.self).pointee
        guard hints.search == 1, hints.secure == 0, hints.multiple == 0,
          hints.markdown == 0, hints.selection_change == 0, hints.content_sizing == 0,
          hints.coloured == 0
        else { throw WatchRefusal("Only nonsecure single-line search is supported (node \(id)).") }
        admittedSearches.insert(id)
        title = string { exact_snapshot_text(snapshot, id, $0) }
        target = ExactSceneTarget(revision: header.revision, node: id, generation: node.generation)
        isField = true
      default:
        throw WatchRefusal("Unsupported watch node \(id) kind=\(node.kind) flags=\(node.flags) role=\(exact_snapshot_role(snapshot, id))")
      }
      let name = string { exact_snapshot_name(snapshot, id, $0) }
      let font = exact_snapshot_font(snapshot, id)?.pointee.size ?? size.font
      items.append(
        WatchItem(
          id: id, frame: frame, title: title, name: name,
          font: CGFloat(font), target: target, isField: isField,
          enabled: exact_snapshot_accepts_target(snapshot, id, node.generation),
          hidden: exact_snapshot_inert(snapshot, id)))
    }
    searches = admittedSearches
    self.buttons = buttons
    return WatchFrame(items: items, ack: ack)
  }

  private func projectProduct(_ ids: [UInt32], _ ack: ExactSceneAcknowledgement) throws -> WatchFrame {
    func children(_ id: UInt32) -> [UInt32] {
      var n = 0
      return Array(UnsafeBufferPointer(start: exact_snapshot_children(snapshot, id, &n), count: n))
    }
    func state(_ id: UInt32) -> UInt32 {
      exact_snapshot_row(snapshot, SceneTable.authored.rawValue, UInt64(id))?
        .assumingMemoryBound(to: ExactSceneAuthored.self).pointee.state ?? 0
    }
    func hidden(_ id: UInt32) -> Bool {
      if state(id) & SceneState.displayNone != 0 || exact_snapshot_inert(snapshot,id) { return true }
      if let d = exact_snapshot_row(snapshot,SceneTable.dialog.rawValue,UInt64(id))?
        .assumingMemoryBound(to:ExactSceneDialog.self).pointee, d.commanded != 0 { return true }
      if let part = exact_snapshot_row(snapshot,SceneTable.dialogpart.rawValue,UInt64(id))?
        .assumingMemoryBound(to:ExactSceneDialogPart.self).pointee,
        let d = exact_snapshot_row(snapshot,SceneTable.dialog.rawValue,UInt64(part.owner))?
        .assumingMemoryBound(to:ExactSceneDialog.self).pointee, d.commanded != 0 { return true }
      return false
    }
    func text(_ id: UInt32) -> String {
      string { exact_snapshot_text(snapshot,id,$0) }
    }
    func name(_ id: UInt32) -> String {
      string { exact_snapshot_name(snapshot,id,$0) }
    }
    func symbol(_ id: UInt32) -> String {
      guard let source = exact_snapshot_row(snapshot, SceneTable.imagesource.rawValue, UInt64(id))?
        .assumingMemoryBound(to: ExactSceneImageSource.self).pointee, source.kind == 2 else { return "" }
      return string { exact_snapshot_side_text(snapshot, SceneTable.imagesource.rawValue, UInt64(id),$0) }
    }
    func symbolStyle(_ id: UInt32) -> (UInt32?,UInt32) {
      guard let style = exact_snapshot_row(snapshot,SceneTable.imagestyle.rawValue,UInt64(id))?
        .assumingMemoryBound(to:ExactSceneImageStyle.self).pointee else { return (nil,0) }
      return (style.tint == 1 ? style.dark : nil, style.symbol_ink)
    }
    func content(_ id: UInt32) -> (String,String,UInt32?,UInt32) {
      if hidden(id) { return ("","",nil,0) }
      let node = exact_snapshot_node(snapshot,id).pointee
      if node.kind == SceneKind.text.rawValue { return (text(id),"",nil,0) }
      if node.kind == SceneKind.image.rawValue { return ("",symbol(id),symbolStyle(id).0,symbolStyle(id).1) }
      let kids = children(id)
      let values = kids.map(content)
      let texts = kids.filter { exact_snapshot_node(snapshot,$0).pointee.kind == SceneKind.text.rawValue }
      let adjacent = texts.count > 1 && texts.count == kids.count &&
        zip(texts,texts.dropFirst()).allSatisfy { a,b in
          let l = exact_snapshot_node(snapshot,a).pointee.frame
          let r = exact_snapshot_node(snapshot,b).pointee.frame
          return abs(l.maxX-r.minX) <= 1.0 && abs(l.minY-r.minY) <= 1.0
        }
      return (values.map{$0.0}.filter{ !$0.isEmpty }.joined(separator: adjacent ? "" : "\n"),
                values.first(where:{ !$0.1.isEmpty })?.1 ?? "",values.first(where:{ !$0.1.isEmpty })?.2,values.first(where:{ !$0.1.isEmpty })?.3 ?? 0)
    }
    buttons.removeAll()
    searches.removeAll()
    controls.removeAll()
    var items = [WatchItem]()
    var heading: String?
    var listTitle: String?
    func append(_ id: UInt32, _ title: String, _ icon: String = "", _ target: Bool = false, _ field: Bool = false, toggle: Bool? = nil, options: [WatchOption] = [], tint: UInt32? = nil, inkRole: UInt32 = 0, iconOnly: Bool = false) {
      let node = exact_snapshot_node(snapshot,id).pointee
      let item = WatchItem(id:id,frame:node.frame,title:title,name:name(id),font:CGFloat(size.font),
        target:target ? ExactSceneTarget(revision:ack.revision,node:id,generation:node.generation) : nil,
        isField:field,enabled:exact_snapshot_accepts_target(snapshot,id,node.generation),hidden:false,
        icon:icon,iconTint:tint,iconRole:inkRole,iconOnly:iconOnly,parent:exact_snapshot_parent(snapshot,id),selected:state(id) & SceneState.selected != 0,toggle:toggle,options:options)
      items.append(item)
    }
    func visit(_ id: UInt32) throws {
      if hidden(id) { return }
      if let d = exact_snapshot_row(snapshot,SceneTable.dialog.rawValue,UInt64(id))?
        .assumingMemoryBound(to:ExactSceneDialog.self).pointee, d.commanded == 0 {
        throw WatchRefusal("Native watch dialog is not yet admitted")
      }
      let node = exact_snapshot_node(snapshot,id).pointee
      let kind = SceneKind(rawValue: node.kind)
      if kind == .button || kind == .pressable || (kind == .box && node.flags & SceneFlag.pressable != 0) {
        let (body, icon, tint, inkRole) = content(id)
        let label = body.isEmpty ? name(id) : body
        guard !label.isEmpty else { throw WatchRefusal("Unlabeled native action node \(id)") }
        buttons.insert(id)
        append(id,label,icon,true,tint:tint,inkRole:inkRole,iconOnly:body.isEmpty && !icon.isEmpty)
        return
      }
      switch kind {
      case .box,.scroll,.head:
        if exact_snapshot_role(snapshot,id) == SceneRole.list.rawValue && !name(id).isEmpty && listTitle == nil {
          listTitle = name(id)
        }
        // Preserve a noninteractive row's authored text grouping. Do not erase nested controls.
        let kids = children(id)
        if kind == .box, kids.count > 1, node.frame.height > 0, node.frame.height <= 66,
           kids.allSatisfy({ child in
             let n = exact_snapshot_node(snapshot,child).pointee
             return n.kind == SceneKind.text.rawValue || n.kind == SceneKind.image.rawValue
           }), kids.contains(where:{ exact_snapshot_node(snapshot,$0).pointee.kind == SceneKind.text.rawValue }) {
          let (body,icon,tint,inkRole) = content(id)
          if !body.isEmpty { append(id,body,icon,tint:tint,inkRole:inkRole); return }
        }
        for child in kids { try visit(child) }
      case .text:
        let label = text(id)
        if !label.isEmpty && node.frame.height > 0 && node.frame.width > 0 {
          if heading == nil && exact_snapshot_role(snapshot,id) == SceneRole.heading.rawValue {
            heading = label
          } else { append(id,label) }
        }
      case .image:
        if !name(id).isEmpty && !symbol(id).isEmpty { append(id,name(id),symbol(id),tint:symbolStyle(id).0,inkRole:symbolStyle(id).1) }
      case .field:
        guard let row = exact_snapshot_row(snapshot,SceneTable.fieldhints.rawValue,UInt64(id))?
          .assumingMemoryBound(to:ExactSceneFieldHints.self).pointee,
          row.secure == 0, row.multiple == 0, node.flags & SceneFlag.fieldMultiline == 0
          else { append(id,"Unsupported input on this watch"); return }
        searches.insert(id)
        append(id,text(id).isEmpty ? name(id) : text(id),"magnifyingglass",true,true)
      case .nativeview,.canvas,.webview,.video:
        throw WatchRefusal("Native watch presentation unavailable for node \(id) kind \(node.kind)")
      case .switch,.checkbox:
        controls.insert(id)
        append(id,name(id).isEmpty ? text(id) : name(id),"",true,toggle:state(id) & SceneState.checked != 0)
      case .select:
        controls.insert(id)
        let options = children(id).map { child in
          let label = text(child)
          let explicit = exact_snapshot_row(snapshot,SceneTable.label.rawValue,UInt64(child)) != nil
          let value = explicit ? name(child) : label
          return WatchOption(label:label.isEmpty ? value : label,value:value,
            enabled:exact_snapshot_node(snapshot,child).pointee.flags & SceneFlag.disabled == 0)
        }
        let current = options.first(where:{ $0.value == text(id) })?.label ?? text(id)
        append(id,current.isEmpty ? name(id) : current,"chevron.up.chevron.down",true,options:options)
      case .radio,.range,.file,.date,.time,.datetimelocal,.progress:
        append(id, (name(id).isEmpty ? text(id) : name(id)) + " (unavailable on this watch)")
      default:
        throw WatchRefusal("Unsupported watch projection kind \(node.kind)")
      }
    }
    for id in ids where exact_snapshot_parent(snapshot,id) < 0 { try visit(id) }
    // Native navigation headers are covered in the body scene and represented as
    // Chrome/ChromeItem side rows. Reuse their live Exact targets, never synthesize
    // product actions or route names in WatchKit.
    var entryCount = 0
    let entryRows = Array(UnsafeBufferPointer(start:exact_snapshot_entries(snapshot,&entryCount),count:entryCount))
    let active = entryRows.filter { $0.node != 0 && $0.presented_stack != 0 }
    let route = (active.isEmpty ? entryRows.filter { $0.node != 0 } : active).last
    var chromeTitle: String?
    // A labeled native switch/select/field is the row itself. Its sibling
    // static text is redundant when it exactly repeats that control's accessible label.
    let controlsByParent = Dictionary(grouping:items.filter {
      $0.toggle != nil || !$0.options.isEmpty || $0.isField
    },by:{ $0.parent })
    items = items.compactMap { item in
      if item.target == nil, let siblings=controlsByParent[item.parent],
         siblings.contains(where:{ !$0.name.isEmpty && $0.name == item.title }) { return nil }
      var result=item
      if (item.isField || !item.options.isEmpty), !item.name.isEmpty, !item.title.isEmpty,
         item.title != item.name { result.title = item.name + "\n" + item.title }
      return result
    }
    let body = items
    if let route, let chrome = exact_snapshot_row(snapshot, SceneTable.chrome.rawValue,UInt64(route.node))?
      .assumingMemoryBound(to:ExactSceneChrome.self).pointee, chrome.bar != 2 {
      let title = string { exact_snapshot_side_text(snapshot,SceneTable.chrome.rawValue,UInt64(route.node),$0) }
      if !title.isEmpty { chromeTitle = title }
      let known = Set(items.map(\.id))
      items = []
      func chromeSpec(_ id:UInt32) -> (String,String,String) {
        var bytes = string { exact_snapshot_side_text(snapshot,SceneTable.chromeitem.rawValue,UInt64(id),$0) }.utf8[...]
        func field() -> String {
          guard let end = bytes.firstIndex(where:{ !(48...57).contains($0) }),bytes[end] == 58,
            let n = Int(String(decoding:bytes[..<end],as:UTF8.self)), n >= 0 else { return "" }
          let chunk = bytes[bytes.index(after:end)...].prefix(n)
          guard chunk.count == n else { return "" }
          bytes = bytes[chunk.endIndex...]
          return String(decoding:chunk,as:UTF8.self)
        }
        return (field(),field(),field())
      }
      if chrome.back != 0 && !known.contains(chrome.back),
         let n = exact_snapshot_node(snapshot,chrome.back),
         exact_snapshot_accepts_target(snapshot,chrome.back,n.pointee.generation) {
        buttons.insert(chrome.back)
        let label = name(chrome.back)
        append(chrome.back,label.isEmpty ? "Back" : label,"chevron.backward",true)
      }
      let controls = ids.compactMap { id -> (UInt32,ExactSceneChromeItem)? in
        guard !known.contains(id), exact_snapshot_native_chrome_control_exposed(snapshot,id),
          let item = exact_snapshot_row(snapshot,SceneTable.chromeitem.rawValue,UInt64(id))?
            .assumingMemoryBound(to:ExactSceneChromeItem.self).pointee,
          item.route == route.node, item.header == chrome.header,
          exact_snapshot_node(snapshot,id).pointee.kind != SceneKind.field.rawValue else { return nil }
        return (id,item)
      }.sorted { $0.1.ordinal < $1.1.ordinal }
      for (id,_) in controls {
        let (title,symbol,label) = chromeSpec(id)
        let display = title.isEmpty ? (label.isEmpty ? name(id) : label) : title
        let icon = symbol.hasPrefix("symbol:") ? String(symbol.dropFirst(7)) : symbol
        if !display.isEmpty { buttons.insert(id); append(id,display,icon,true) }
      }
      items += body
    }
    print("Watch product revision \(ack.revision) nodes=\(ids.count) nativeRows=\(items.count) title=\(heading ?? "")")
    let documentTitle = string { exact_snapshot_title(snapshot,$0) }
    let title = chromeTitle ?? heading ?? listTitle ?? (documentTitle.isEmpty ? nil : documentTitle)
    let receipt = items.map { "\($0.id) \($0.frame) \($0.title) \($0.icon) \($0.iconTint.map(String.init) ?? "-")" }.joined(separator:"\n")
    try? ("title=\(title ?? "") document=\(documentTitle) list=\(listTitle ?? "")\n" + receipt).write(to:FileManager.default.temporaryDirectory.appendingPathComponent("watch-rows.txt"),atomically:true,encoding:.utf8)
    return WatchFrame(items:items,ack:ack,title:title)
  }
}
