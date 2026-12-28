// LLP 1172.016 E7. Only value snapshots cross from the live session to SwiftUI.
import Foundation

struct WatchSize: Equatable, Sendable {
  let width, height, font: Float
}

enum WatchEvent: Sendable {
  case size(WatchSize)
  case press(ExactSceneTarget)
  case text(ExactSceneTarget, String)
  case shown(ExactSceneAcknowledgement)
}

struct WatchItem: Identifiable, Sendable {
  let id: UInt32
  let frame: CGRect
  let title, name: String
  let font: CGFloat
  let target: ExactSceneTarget?
  let isField: Bool
  let enabled: Bool
  let hidden: Bool
}

struct WatchFrame: Sendable {
  let items: [WatchItem]
  let ack: ExactSceneAcknowledgement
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

  func send(_ event: WatchEvent) throws -> WatchFrame? {
    if let session { return try session.send(event) }
    guard case .size(let size) = event else {
      throw WatchRefusal("Supply the watch viewport before input.")
    }
    let opened = try Session(data: Data(contentsOf: plan), size: size, measure: measure)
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
  private var searches = Set<UInt32>()
  private var buttons = Set<UInt32>()

  init(data: Data, size: WatchSize, measure: ExactMeasure) throws {
    guard
      let handle = data.withUnsafeBytes({
        exact_session_create(
          $0.bindMemory(to: UInt8.self).baseAddress, $0.count, 1,
          size.width, size.height, size.font, measure, nil)
      })
    else { throw WatchRefusal("Cannot open watch session. Check the compiled entry.") }
    raw = handle
    snapshot = exact_snapshot_create()
    self.size = size
    let error = string { exact_session_error(handle, $0) }
    if !error.isEmpty { throw WatchRefusal(error) }
  }

  deinit {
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
      accepted = exact_session_acknowledge(raw, &ack)
    }
    guard accepted else {
      let error = string { exact_session_error(raw, $0) }
      throw WatchRefusal(error.isEmpty ? "Watch turn refused. Reopen the app." : error)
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
}
