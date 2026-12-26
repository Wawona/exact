import AppKit
import SwiftUI

func postMacControlValue(
  host: SessionView?, nodeId: UInt32, value: String, emitChange: Bool = true
) {
  guard let host, let session = host.session, let snapshot = host.snapshot,
    let node = snapshot.node(nodeId)
  else { return }
  let target = ExactSceneTarget(
    revision: snapshot.header.revision, node: nodeId, generation: node.generation)
  _ = postAppNativeEvent(session, target, SceneNativeEvent.controlinput.rawValue, value, snapshot)
  if emitChange {
    _ = postAppNativeEvent(
      session, target, SceneNativeEvent.controlchange.rawValue, value, snapshot)
  }
  host.take()
}

@MainActor protocol MacFormControl: NSView {
  var nodeId: UInt32 { get }
  func resetForRecycle(newId: UInt32)
  func configure(
    _ host: SessionView, _ id: UInt32, _ snapshot: Snapshot, _ disabled: Bool, _ label: String,
    _ testId: String?
  )
}

class MacFormView: NSView, MacFormControl {
  private(set) var nodeId: UInt32
  private weak var host: SessionView?
  let control: NSControl
  private var syncing = false
  private var lastAx: (String, String)?

  init(nodeId: UInt32, frame: NSRect, control: NSControl, action: Selector) {
    self.nodeId = nodeId
    self.control = control
    super.init(frame: frame)
    wantsLayer = true
    control.target = self
    control.action = action
    addSubview(control)
  }

  @available(*, unavailable)
  required init?(coder: NSCoder) { preconditionFailure("create form controls programmatically") }

  override var isFlipped: Bool { true }

  override func layout() {
    super.layout()
    let frame = controlFrame
    if control.frame != frame { control.frame = frame }
  }

  var controlFrame: NSRect { bounds }

  func resetForRecycle(newId: UInt32) {
    nodeId = newId
    lastAx = nil
  }

  func configure(
    _ host: SessionView, _ id: UInt32, _ snapshot: Snapshot, _ disabled: Bool, _ label: String,
    _ testId: String?
  ) {
    self.host = host
    syncing = true
    defer { syncing = false }
    applyValue(snapshot, id)
    if control.isEnabled == disabled { control.isEnabled = !disabled }
    let alpha: CGFloat = disabled ? 0.45 : 1.0
    if alphaValue != alpha { alphaValue = alpha }
    let tid = testId ?? ""
    guard lastAx?.0 != label || lastAx?.1 != tid else { return }
    if lastAx?.0 != label { control.setAccessibilityLabel(label) }
    if lastAx?.1 != tid {
      setAccessibilityIdentifier(tid)
      control.setAccessibilityIdentifier(tid)
    }
    lastAx = (label, tid)
  }

  private func applyValue(_ snapshot: Snapshot, _ id: UInt32) {
    if let select = self as? SceneSelectView {
      select.updateChoices(snapshot)
      return
    }
    let row: ExactSceneFormControl? = snapshot.row(id, .formcontrol)
    let flags = row?.flags ?? 0
    if let range = self as? SceneRangeView {
      range.updateBounds(flags & 4 != 0 ? row : nil)
      return
    }
    let authored: ExactSceneAuthored? = snapshot.row(id, .authored)
    let checked = flags & 1 != 0 || (authored?.state ?? 0) & macFormCheckedMask != 0
    if let box = self as? SceneCheckboxView {
      box.updateState(checked, mixed: flags & 2 != 0)
    } else if let view = self as? SceneSwitchView {
      let state: NSControl.StateValue = checked ? .on : .off
      if view.toggle.state != state { view.toggle.state = state }
      view.applySectionTint(scope: macSectionAccentScope(snapshot, id))
    }
  }

  func send(_ value: String, commit: Bool = true) {
    guard !syncing else { return }
    postMacControlValue(host: host, nodeId: nodeId, value: value, emitChange: commit)
  }
}

final class SceneSelectView: MacFormView {
  let popup = NSPopUpButton(frame: .zero, pullsDown: false)
  private struct Choice: Equatable {
    let title: String, value: String
    let enabled: Bool

    func hasValue(_ key: String) -> Bool { value.utf8.elementsEqual(key.utf8) }

    static func == (lhs: Choice, rhs: Choice) -> Bool {
      lhs.enabled == rhs.enabled && lhs.title == rhs.title && lhs.hasValue(rhs.value)
    }
  }

  private var choices: [Choice] = []

  init(nodeId: UInt32, frame: NSRect = .zero) {
    popup.autoenablesItems = false
    super.init(nodeId: nodeId, frame: frame, control: popup, action: #selector(selectionChanged))
  }

  override func resetForRecycle(newId: UInt32) {
    super.resetForRecycle(newId: newId)
    choices.removeAll(keepingCapacity: true)
    popup.removeAllItems()
  }

  fileprivate func updateChoices(_ snapshot: Snapshot) {
    func option(_ id: UInt32) -> Choice? {
      guard let node = snapshot.node(id) else { return nil }
      let title = snapshot.text(id)
      // An explicit value, including the empty string, occupies the option's label row.
      let explicit: ExactSceneLabel? = snapshot.row(id, .label)
      return Choice(
        title: title, value: explicit == nil ? title : snapshot.name(id),
        enabled: node.flags & SceneFlag.disabled == 0 && !snapshot.inert(id))
    }
    let ids = snapshot.children(nodeId)
    let unchanged =
      ids.count == choices.count && ids.indices.allSatisfy { option(ids[$0]) == choices[$0] }
    if !unchanged {
      choices = ids.compactMap(option)
      popup.removeAllItems()
      for choice in choices {
        // NSPopUpButton.addItem(withTitle:) merges equal titles, shifting later indices.
        let item = NSMenuItem(title: choice.title, action: nil, keyEquivalent: "")
        item.isEnabled = choice.enabled
        popup.menu?.addItem(item)
      }
    }
    let value = snapshot.text(nodeId)
    if let index = choices.firstIndex(where: { $0.hasValue(value) })
      ?? choices.firstIndex(where: { $0.enabled }) ?? choices.indices.first,
      popup.indexOfSelectedItem != index
    {
      popup.selectItem(at: index)
    }
  }

  func selectValueFromScript(_ value: String) -> Bool {
    guard popup.isEnabled,
      let index = choices.firstIndex(where: { $0.enabled && $0.hasValue(value) })
    else { return false }
    popup.selectItem(at: index)
    selectionChanged()
    return true
  }

  @objc private func selectionChanged() {
    let index = popup.indexOfSelectedItem
    guard popup.isEnabled, choices.indices.contains(index), choices[index].enabled else { return }
    send(choices[index].value)
  }
}

final class SceneCheckboxView: MacFormView {
  let button = NSButton(checkboxWithTitle: "", target: nil, action: nil)

  init(nodeId: UInt32, frame: NSRect = .zero) {
    super.init(nodeId: nodeId, frame: frame, control: button, action: #selector(toggled))
  }

  override func resetForRecycle(newId: UInt32) {
    super.resetForRecycle(newId: newId)
    button.state = .off
  }

  func updateState(_ checked: Bool, mixed: Bool) {
    // AppKit otherwise cycles from off to mixed on the first click.
    if button.allowsMixedState != mixed { button.allowsMixedState = mixed }
    let next: NSControl.StateValue = mixed ? .mixed : (checked ? .on : .off)
    if button.state != next { button.state = next }
  }

  @objc func toggled() { send(String(button.state == .on)) }
}

/// Walk ancestors for the nearest `ColourScope` with an explicit accent tint.
/// Matches Exact 2 per-section switch tinting (`ControlKindsMac.swift:60-120`).
private func macSectionAccentScope(_ snapshot: Snapshot, _ id: UInt32) -> (light: UInt32, dark: UInt32)? {
  var current: UInt32? = id
  while let node = current {
    if let scope: ExactSceneColourScope = snapshot.row(node, .colourscope),
      scope.accent != SceneScopeAccent.inherit.rawValue
    {
      return scope.accent == SceneScopeAccent.rgba.rawValue ? (scope.light, scope.dark) : nil
    }
    current = UInt32(exactly: snapshot.parent(node))
  }
  return nil
}

/// NSSwitch has no per-instance on-state tint. A SwiftUI switch adopts `.tint`,
/// while the underlying NSSwitch remains the control the host reads, writes,
/// and exposes to accessibility.
@MainActor private final class SwitchTintModel: ObservableObject {
  @Published var on = false
  @Published var tint = Color.accentColor
}

private struct TintedSwitch: View {
  @ObservedObject var model: SwitchTintModel
  var flip: (Bool) -> Void
  var body: some View {
    Toggle("", isOn: Binding(get: { model.on }, set: { model.on = $0; flip($0) }))
      .labelsHidden()
      .toggleStyle(.switch)
      .tint(model.tint)
  }
}

final class MacTintedNSSwitch: NSSwitch {
  fileprivate var hidesNativeFace = false
  fileprivate var onStateDidChange: ((NSControl.StateValue) -> Void)?

  override var state: NSControl.StateValue {
    didSet { onStateDidChange?(state) }
  }

  override func draw(_ dirtyRect: NSRect) {
    if !hidesNativeFace { super.draw(dirtyRect) }
  }

  override func mouseDown(with event: NSEvent) {
    if !hidesNativeFace { super.mouseDown(with: event) }
  }
}

final class SceneSwitchView: MacFormView {
  let toggle = MacTintedNSSwitch(frame: .zero)
  private let tintModel = SwitchTintModel()
  private var tintHost: NSHostingView<TintedSwitch>?
  private var sectionAccent: (light: UInt32, dark: UInt32)?
  private var writingState = false

  init(nodeId: UInt32, frame: NSRect = .zero) {
    super.init(nodeId: nodeId, frame: frame, control: toggle, action: #selector(toggled))
    toggle.onStateDidChange = { [weak self] state in
      guard let self, !self.writingState else { return }
      let isOn = state == .on
      if self.tintModel.on != isOn { self.tintModel.on = isOn }
    }
  }

  override var controlFrame: NSRect {
    let size = toggle.intrinsicContentSize
    let x = bounds.width >= size.width ? (bounds.width - size.width) * 0.5 : (bounds.width - size.width)
    return NSRect(
      x: x,
      y: max(0, (bounds.height - size.height) * 0.5),
      width: size.width, height: size.height)
  }

  override func layout() {
    super.layout()
    if let tintHost {
      let f = controlFrame
      if tintHost.frame != f { tintHost.frame = f }
    }
  }

  override func viewDidChangeEffectiveAppearance() {
    super.viewDidChangeEffectiveAppearance()
    refreshTintColor()
  }

  func applySectionTint(scope: (light: UInt32, dark: UInt32)?) {
    sectionAccent = scope
    guard scope != nil else {
      toggle.hidesNativeFace = false
      tintHost?.removeFromSuperview()
      tintHost = nil
      toggle.needsDisplay = true
      return
    }
    refreshTintColor()
    let isOn = toggle.state == .on
    if tintModel.on != isOn { tintModel.on = isOn }
    let face = TintedSwitch(model: tintModel) { [weak self] on in
      guard let self, self.toggle.isEnabled else { return }
      let next: NSControl.StateValue = on ? .on : .off
      guard self.toggle.state != next else { return }
      self.writingState = true
      self.toggle.state = next
      self.writingState = false
      self.toggled()
    }
    if let tintHost {
      tintHost.rootView = face
      tintHost.frame = controlFrame
    } else {
      let host = NSHostingView(rootView: face)
      host.setAccessibilityElement(false)
      host.frame = controlFrame
      addSubview(host)
      tintHost = host
    }
    toggle.hidesNativeFace = true
    toggle.needsDisplay = true
  }

  private func refreshTintColor() {
    guard let scope = sectionAccent else { return }
    let dark = macViewIsDark(self)
    tintModel.tint = Color(nsColor: packedNSColor(dark ? scope.dark : scope.light))
  }

  override func resetForRecycle(newId: UInt32) {
    super.resetForRecycle(newId: newId)
    toggle.state = .off
    applySectionTint(scope: nil)
  }

  @objc func toggled() { send(String(toggle.state == .on)) }
}

final class SceneRangeView: MacFormView {
  let slider = NSSlider(frame: .zero)

  init(nodeId: UInt32, frame: NSRect = .zero) {
    slider.isContinuous = true
    super.init(nodeId: nodeId, frame: frame, control: slider, action: #selector(sliderChanged))
  }

  // Ignoring the cell alone promotes its value indicator into the parent.
  override func accessibilityChildren() -> [Any]? {
    slider.cell?.isAccessibilityElement() == false ? [] : super.accessibilityChildren()
  }

  override func resetForRecycle(newId: UInt32) {
    super.resetForRecycle(newId: newId)
    updateBounds(nil)
  }

  fileprivate func updateBounds(_ row: ExactSceneFormControl?) {
    let lower = Double(row?.min ?? 0)
    let upper = max(lower, Double(row?.max ?? 100))
    if slider.minValue != lower { slider.minValue = lower }
    if slider.maxValue != upper { slider.maxValue = upper }
    // AppKit uses this increment for accessibility and arrow keys. Zero selects its default.
    let step = Double(row?.step ?? 0)
    let inc = step.isFinite && step > 0 ? step : 0
    if slider.altIncrementValue != inc { slider.altIncrementValue = inc }
    let val = min(upper, max(lower, Double(row?.value ?? 50)))
    if slider.doubleValue != val { slider.doubleValue = val }
  }

  // Let the engine snap the original value to the authored step before narrowing to Float.
  func setValueFromScript(_ value: String) -> Bool {
    guard let parsed = Double(value.trimmingCharacters(in: .whitespaces)), parsed.isFinite
    else { return false }
    send(String(parsed))
    return true
  }

  @objc private func sliderChanged() {
    let event = NSApp.currentEvent?.type
    let commit = event == .leftMouseUp || event == .keyDown || event == nil
    send(String(slider.doubleValue), commit: commit)
  }
}

@MainActor func macFormControlNodeId(_ view: NSView) -> UInt32? {
  (view as? MacFormControl)?.nodeId
}

@MainActor func macFocusTargetView(_ view: NSView) -> NSView {
  (view as? MacFormView)?.control ?? (view as? NSScrollView)?.documentView ?? view
}

@MainActor func resetRecycledMacFormControl(_ view: NSView, newId: UInt32) {
  (view as? MacFormControl)?.resetForRecycle(newId: newId)
}

@MainActor func scriptMacSelectControl(_ view: NSView, _ value: String) -> Bool {
  (view as? SceneSelectView)?.selectValueFromScript(value) ?? false
}

@MainActor func scriptMacToggleControl(_ view: NSView) -> Bool {
  if let box = view as? SceneCheckboxView {
    box.button.state = box.button.state == .on ? .off : .on
    box.toggled()
  } else if let view = view as? SceneSwitchView {
    view.toggle.state = view.toggle.state == .on ? .off : .on
    view.toggled()
  } else {
    return false
  }
  return true
}

@MainActor func scriptMacRangeControl(_ view: NSView, _ value: String) -> Bool {
  (view as? SceneRangeView)?.setValueFromScript(value) ?? false
}

@MainActor func configureMacFormControlView(
  _ view: NSView, _ id: UInt32, _ node: ExactSceneNode, _ snapshot: Snapshot, _ host: SessionView,
  _ disabled: Bool, _ inert: Bool, _ testId: String?
) -> Bool {
  guard isFormControlSceneKind(node.kind), let form = view as? MacFormControl else { return false }
  let off = disabled || inert
  if let control = macFocusTargetView(view) as? NSControl, control.isEnabled == off {
    host.keyViewLoopDirty = true
  }
  form.configure(host, id, snapshot, off, snapshot.name(id), testId)
  return true
}
