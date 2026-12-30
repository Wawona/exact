import UIKit

/// Shared TV stock chrome for CAROL-003 contrast / density (Ben visual review).
enum StockTVChrome {
  /// Section headers / secondary chrome on black. Target >=7:1 (≈ white 0.78).
  static let headerOnBlack = UIColor(white: 0.78, alpha: 1)
  /// Unfocused subtitle on black (kept light for reading distance).
  static let secondaryOnBlack = UIColor(white: 0.72, alpha: 1)
  /// Secondary on the white focus plate.
  static let secondaryOnFocus = UIColor(white: 0.22, alpha: 1)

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
      label.leadingAnchor.constraint(equalTo: wrap.leadingAnchor, constant: 8),
      label.trailingAnchor.constraint(equalTo: wrap.trailingAnchor, constant: -8),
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
    // Narrow the TV list gutters so rows are not edge-to-edge stadiums.
    tableView.directionalLayoutMargins = NSDirectionalEdgeInsets(
      top: 0, leading: 160, bottom: 0, trailing: 160)
  }
}
