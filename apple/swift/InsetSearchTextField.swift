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
    if leftView == nil {
      let config = UIImage.SymbolConfiguration(pointSize: 13, weight: .regular)
      let icon = UIImageView(image: UIImage(systemName: "magnifyingglass", withConfiguration: config))
      icon.tintColor = .secondaryLabel
      icon.contentMode = .scaleAspectFit
      icon.frame = CGRect(x: 0, y: 0, width: 18, height: 18)
      icon.isAccessibilityElement = false
      leftView = icon
    }
    leftViewMode = .always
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
    withContentBounds(bounds) { super.textRect(forBounds: $0) }
  }

  override func editingRect(forBounds bounds: CGRect) -> CGRect {
    withContentBounds(bounds) { super.editingRect(forBounds: $0) }
  }

  override func placeholderRect(forBounds bounds: CGRect) -> CGRect {
    withContentBounds(bounds) { super.placeholderRect(forBounds: $0) }
  }

  override func leftViewRect(forBounds bounds: CGRect) -> CGRect {
    withContentBounds(bounds) { super.leftViewRect(forBounds: $0) }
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
