import UIKit

final class InsetSearchTextField: UISearchTextField, PaddedField {
  var contentInsets = UIEdgeInsets.zero
  private var insetting = false

  override init(frame: CGRect) {
    super.init(frame: frame)
    ensureSearchAffordances()
  }

  required init?(coder: NSCoder) {
    super.init(coder: coder)
    ensureSearchAffordances()
  }

  private func ensureSearchAffordances() {
    clearButtonMode = .whileEditing
    let config = UIImage.SymbolConfiguration(pointSize: 14, weight: .regular)
    let icon = UIImageView(image: UIImage(systemName: "magnifyingglass", withConfiguration: config))
    icon.tintColor = .secondaryLabel
    icon.contentMode = .scaleAspectFit
    icon.isAccessibilityElement = false
    leftView = icon
    leftViewMode = .always
  }

  override func leftViewRect(forBounds bounds: CGRect) -> CGRect {
    let inset = insetContentBounds(bounds, contentInsets)
    let side = min(max(14, inset.height), 18)
    let y = inset.minY + (inset.height - side) * 0.5
    return CGRect(x: inset.minX, y: y, width: side, height: side)
  }

  private func textBoundsAfterIcon(_ bounds: CGRect) -> CGRect {
    let inset = insetContentBounds(bounds, contentInsets)
    guard leftView != nil else { return inset }
    let iconRect = leftViewRect(forBounds: bounds)
    let x = min(inset.maxX, iconRect.maxX + 6)
    return CGRect(x: x, y: inset.minY, width: max(0, inset.maxX - x), height: inset.height)
  }

  // UIKit asks for other rectangles while measuring one. Inset only the outer call.
  private func withContentBounds(_ bounds: CGRect, _ body: (CGRect) -> CGRect) -> CGRect {
    guard !insetting, contentInsets != .zero else { return body(bounds) }
    let inset = insetContentBounds(bounds, contentInsets)
    insetting = true
    defer { insetting = false }
    return body(CGRect(origin: .zero, size: inset.size)).offsetBy(
      dx: inset.origin.x, dy: inset.origin.y)
  }

  override func textRect(forBounds bounds: CGRect) -> CGRect {
    let base = textBoundsAfterIcon(bounds)
    let clearWidth: CGFloat = clearButtonMode != .never ? 22 : 0
    return CGRect(
      x: base.minX, y: base.minY,
      width: max(0, base.width - clearWidth), height: base.height)
  }

  override func editingRect(forBounds bounds: CGRect) -> CGRect {
    textRect(forBounds: bounds)
  }

  override func placeholderRect(forBounds bounds: CGRect) -> CGRect {
    textRect(forBounds: bounds)
  }

  override func rightViewRect(forBounds bounds: CGRect) -> CGRect {
    withContentBounds(bounds) { super.rightViewRect(forBounds: $0) }
  }

  override func clearButtonRect(forBounds bounds: CGRect) -> CGRect {
    withContentBounds(bounds) { super.clearButtonRect(forBounds: $0) }
  }
}

extension SessionView {
  typealias PlatformSearchField = InsetSearchTextField
}
