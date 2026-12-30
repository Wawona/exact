import UIKit

/// Shared TV stock chrome for CAROL-003 contrast / density (Ben visual review).
enum StockTVChrome {
  /// One leading inset for toolbar, section labels, cards, and detail.
  static let listInset: CGFloat = 240

  /// tvOS UITableView can become the focused item and swallow Up from the
  /// first controls. Keep cells and toolbar buttons as the only focus targets.
  final class FocusTableView: UITableView {
    override var canBecomeFocused: Bool { false }
  }
  /// Section headers / secondary chrome. Dark keeps >=7:1; light inverts.
  static let headerOnBlack = UIColor { trait in
    trait.userInterfaceStyle == .light
      ? UIColor(white: 0.28, alpha: 1) : UIColor(white: 0.78, alpha: 1)
  }
  /// Unfocused subtitle. Contrast-locked for TV distance, adaptive by style.
  static let secondaryOnBlack = UIColor { trait in
    trait.userInterfaceStyle == .light
      ? UIColor(white: 0.32, alpha: 1) : UIColor(white: 0.72, alpha: 1)
  }
  /// Secondary on the focus plate.
  static let secondaryOnFocus = UIColor { trait in
    trait.userInterfaceStyle == .light
      ? UIColor(white: 0.78, alpha: 1) : UIColor(white: 0.22, alpha: 1)
  }

  static func applyNavChrome(_ navigation: UINavigationController?) {
    guard let bar = navigation?.navigationBar else { return }
    // tvOS rejects UINavigationBarAppearance ("legacy customization" only).
    bar.titleTextAttributes = [
      .foregroundColor: UIColor.white,
      .font: UIFont.preferredFont(forTextStyle: .headline),
    ]
    bar.tintColor = .white
    bar.isTranslucent = false
    bar.backgroundColor = .black
  }

  /// Compact in-nav title. Avoids the washed default TV large title plate.
  static func compactTitleView(_ text: String) -> UILabel {
    let label = UILabel()
    label.text = text
    label.textColor = .white
    label.font = .preferredFont(forTextStyle: .headline)
    label.textAlignment = .center
    label.sizeToFit()
    return label
  }

  static func sectionHeader(title: String, width: CGFloat) -> UIView {
    let wrap = UIView(frame: CGRect(x: 0, y: 0, width: width, height: 32))
    let label = UILabel()
    label.translatesAutoresizingMaskIntoConstraints = false
    label.text = title.uppercased()
    label.font = .preferredFont(forTextStyle: .footnote)
    label.textColor = headerOnBlack
    label.accessibilityTraits = .header
    wrap.addSubview(label)
    NSLayoutConstraint.activate([
      label.leadingAnchor.constraint(equalTo: wrap.leadingAnchor, constant: listInset),
      label.trailingAnchor.constraint(equalTo: wrap.trailingAnchor, constant: -listInset),
      label.bottomAnchor.constraint(equalTo: wrap.bottomAnchor, constant: -4),
    ])
    return wrap
  }

  static func disclosureAccessory() -> UIImageView {
    let image = UIImage(systemName: "chevron.right")?
      .withConfiguration(UIImage.SymbolConfiguration(textStyle: .footnote, scale: .medium))
    let view = UIImageView(image: image)
    view.tintColor = secondaryOnBlack
    view.preferredSymbolConfiguration = UIImage.SymbolConfiguration(textStyle: .footnote)
    return view
  }

  static func checkmarkAccessory() -> UIImageView {
    let image = UIImage(systemName: "checkmark")?
      .withConfiguration(UIImage.SymbolConfiguration(textStyle: .body, scale: .medium))
    let view = UIImageView(image: image)
    view.tintColor = secondaryOnBlack
    return view
  }

  static func applyFocusColors(
    to config: inout UIListContentConfiguration,
    focused: Bool,
    accessory: UIImageView?
  ) {
    config.textProperties.font = .preferredFont(forTextStyle: .body)
    config.secondaryTextProperties.font = .preferredFont(forTextStyle: .footnote)
    config.secondaryTextProperties.numberOfLines = 2
    if focused {
      config.textProperties.color = .black
      config.secondaryTextProperties.color = secondaryOnFocus
      config.imageProperties.tintColor = .black
      accessory?.tintColor = .black
    } else {
      config.textProperties.color = .white
      config.secondaryTextProperties.color = secondaryOnBlack
      config.imageProperties.tintColor = .white
      accessory?.tintColor = secondaryOnBlack
    }
  }

  static func tightenTable(_ tableView: UITableView) {
    tableView.backgroundColor = .black
    tableView.rowHeight = UITableView.automaticDimension
    tableView.estimatedRowHeight = 56
    tableView.contentInset = UIEdgeInsets(top: 0, left: 0, bottom: 24, right: 0)
    // Narrow the TV list gutters so rows are not edge-to-edge stadiums.
    // tvOS adds its own row inset on top of layout margins. 160 lands cards
    // on the same 240pt gutter as the toolbar and section labels.
    tableView.directionalLayoutMargins = NSDirectionalEdgeInsets(
      top: 0, leading: 160, bottom: 0, trailing: 160)
    tableView.cellLayoutMarginsFollowReadableWidth = false
  }

  static func toolbarButton(title: String, id: String) -> UIButton {
    let button = UIButton(type: .system)
    button.setTitle(title, for: .normal)
    button.setTitleColor(.white, for: .normal)
    button.setTitleColor(.black, for: .focused)
    button.titleLabel?.font = .preferredFont(forTextStyle: .body)
    button.accessibilityIdentifier = id
    button.accessibilityLabel = title
    button.isAccessibilityElement = true
    return button
  }

  /// tvOS search placeholder defaults near 2.45:1. Force a readable gray.
  static func styleSearchBar(_ bar: UISearchBar) {
    bar.accessibilityIdentifier = "search.bar"
    bar.isAccessibilityElement = false
    let placeholder = NSAttributedString(
      string: bar.placeholder ?? "Machines",
      attributes: [
        .foregroundColor: UIColor(white: 0.78, alpha: 1),
        .font: UIFont.preferredFont(forTextStyle: .title3),
      ]
    )
    bar.barTintColor = .black
    func paint(_ view: UIView) {
      if let field = view as? UITextField {
        field.attributedPlaceholder = placeholder
        field.textColor = .white
        field.accessibilityIdentifier = "search.field"
        field.accessibilityLabel = "Search machines"
        field.isAccessibilityElement = true
      }
      if let label = view as? UILabel {
        let text = label.text ?? ""
        if text == (bar.placeholder ?? "Machines") || text == "Machines" {
          label.textColor = UIColor(white: 0.92, alpha: 1)
        }
      }
      view.subviews.forEach(paint)
    }
    paint(bar)
  }
}
