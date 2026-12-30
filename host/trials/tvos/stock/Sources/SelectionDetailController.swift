import UIKit

/// Stock detail after list / search selection.
final class SelectionDetailController: UIViewController {
  private let titleText: String
  private let detail: String

  init(titleText: String, detail: String) {
    self.titleText = titleText
    self.detail = detail
    super.init(nibName: nil, bundle: nil)
  }

  @available(*, unavailable)
  required init?(coder: NSCoder) {
    fatalError("init(coder:) has not been implemented")
  }

  override func viewDidLoad() {
    super.viewDidLoad()
    title = titleText

    view.backgroundColor = .black
    let label = UILabel()
    label.translatesAutoresizingMaskIntoConstraints = false
    label.text = detail
    // TV default chrome is dark; light primary text for reading distance.
    label.textColor = .white
    label.numberOfLines = 0
    label.font = .preferredFont(forTextStyle: .title3)
    label.accessibilityIdentifier = "detail.body"
    label.accessibilityLabel = detail
    view.addSubview(label)

    NSLayoutConstraint.activate([
      label.leadingAnchor.constraint(equalTo: view.safeAreaLayoutGuide.leadingAnchor, constant: 48),
      label.trailingAnchor.constraint(equalTo: view.safeAreaLayoutGuide.trailingAnchor, constant: -48),
      label.topAnchor.constraint(equalTo: view.safeAreaLayoutGuide.topAnchor, constant: 48),
    ])
  }
}
