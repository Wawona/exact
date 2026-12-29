// Only value snapshots cross from the live session into WatchKit.
import Foundation

struct WatchSize: Equatable, Sendable {
  let width,height,font,contentWidth,leadingMargin,trailingMargin,actionFont,captionFont: Float
}

enum WatchEvent: Sendable {
  case size(WatchSize)
  case press(ExactSceneTarget)
  case text(ExactSceneTarget, String)
  case shown(ExactSceneAcknowledgement)
  case wake
  case control(ExactSceneTarget,String)
}

struct WatchItem: Decodable, Identifiable, Sendable {
  let id,generation: UInt32
  let title,name,icon,action: String
  let iconTint,background: UInt32?
  let layout: WatchLayout
  let enabled,selected,navigationBack: Bool
  let toggle: Bool?
  let options: [WatchOption]
  var target: ExactSceneTarget? = nil
  enum CodingKeys: String, CodingKey { case id,generation,title,name,icon,action,iconTint,background,layout,enabled,selected,navigationBack,toggle,options }
  var isField: Bool { action == "text" }
}

struct WatchLayout: Decodable,Sendable {let width,height,textWidth,buttonSize,buttonCornerRadius,symbolSize,spacerWidth:CGFloat;let font:String;let chromeFallback:Bool}

struct WatchOption: Decodable, Sendable { let label,value: String; let enabled: Bool }

private struct WatchWire: Decodable {
  let title: String?
  let visit: UInt64?
  let route: UInt32?
  let rows: [[WatchItem]]?
  let toolbar: [WatchItem]?
  let toolbarOwner: UInt32?
  let toolbarRole: String?
  let contourOwner: UInt32?
  let error: String?
}

struct WatchFrame: Sendable {
  let rows: [[WatchItem]]
  let toolbar: [WatchItem]
  let contourOwner: UInt32?
  let ack: ExactSceneAcknowledgement
  let title: String?
  let visit: UInt64
  let route: UInt32
  var allItems: [WatchItem] { toolbar + rows.flatMap{$0} }
  var back: WatchItem? { allItems.first(where:{$0.navigationBack}) }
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
  private let measure: ExactMeasure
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

  init(data: Data, ibc: Data?, size: WatchSize, measure: @escaping ExactMeasure) throws {
    self.measure=measure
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
    let metrics=ExactWatchMetrics(viewport_width:size.width,content_width:size.contentWidth,leading_margin:size.leadingMargin,trailing_margin:size.trailingMargin,action_font:size.actionFont,caption_font:size.captionFont)
    guard let bytes=exact_watch_projection(snapshot,raw,metrics,measure,&count), count>0,count<=512*1024 else{throw WatchRefusal("Invalid native watch projection bytes.")}
    let wire = try JSONDecoder().decode(WatchWire.self,from:Data(bytes:bytes,count:count))
    if let error = wire.error { throw WatchRefusal(error) }
    guard let rows=wire.rows, let toolbar=wire.toolbar,
      wire.contourOwner.map({$0>0}) ?? true,
      rows.count<=128,
      rows.allSatisfy({(1...2).contains($0.count) && $0.allSatisfy{["label","press","text","toggle","select"].contains($0.action) && !$0.layout.chromeFallback} && ($0.count==1 || $0.allSatisfy{$0.action=="press"})}),
      toolbar.isEmpty ? (wire.toolbarOwner==nil && wire.toolbarRole==nil) :
        (toolbar.count==2 && (wire.toolbarOwner ?? 0)>0 && ["toolbar","navigation-header"].contains(wire.toolbarRole ?? "") &&
         toolbar.allSatisfy{$0.action=="press" && !$0.navigationBack && $0.layout.chromeFallback}),
      Set((toolbar + rows.flatMap{$0}).map(\.id)).count == toolbar.count + rows.reduce(0,{$0+$1.count})
    else {throw WatchRefusal("Invalid watch projection or duplicate toolbar target.")}
    searches.removeAll(); buttons.removeAll(); controls.removeAll()
    func admit(_ item: WatchItem) -> WatchItem {
      var item=item
      switch item.action {
      case "press": buttons.insert(item.id)
      case "text": searches.insert(item.id)
      case "toggle","select": controls.insert(item.id)
      default: return item
      }
      item.target=ExactSceneTarget(revision:ack.revision,node:item.id,generation:item.generation)
      return item
    }
    let admitted=rows.map{$0.map(admit)}
    let admittedToolbar=toolbar.map(admit)
    #if EXACT_WATCH_TEST_RECEIPT && targetEnvironment(simulator)
    try? Data(bytes:bytes,count:count).write(to:FileManager.default.temporaryDirectory.appendingPathComponent("watch-projection.json"),options:.atomic)
    #endif
    return WatchFrame(rows:admitted,toolbar:admittedToolbar,contourOwner:wire.contourOwner,ack:ack,title:wire.title,visit:wire.visit ?? 0,route:wire.route ?? 0)
  }
}
