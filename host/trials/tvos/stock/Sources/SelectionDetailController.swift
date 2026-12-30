import UIKit

/// Stock detail after list / search selection.
final class SelectionDetailController: UIViewController {
  private let titleText: String
  private let detail: String
  private let back = UIButton(type: .system)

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
    navigationItem.titleView = StockTVChrome.compactTitleView(titleText)
    StockTVChrome.applyNavChrome(navigationController)
    view.accessibilityIdentifier = "detail.screen"
    view.backgroundColor = .black

    back.setTitle("Back", for: .normal)
    back.setTitleColor(.white, for: .normal)
    back.setTitleColor(.black, for: .focused)
    back.accessibilityIdentifier = "detail.back"
    back.accessibilityLabel = "Back"
    back.isAccessibilityElement = true
    back.translatesAutoresizingMaskIntoConstraints = false
    back.addTarget(self, action: #selector(goBack), for: .primaryActionTriggered)
    view.addSubview(back)

    let label = UILabel()
    label.translatesAutoresizingMaskIntoConstraints = false
    label.text = detail
    label.textColor = .white
    label.numberOfLines = 0
    label.font = .preferredFont(forTextStyle: .body)
    label.isAccessibilityElement = true
    label.accessibilityIdentifier = "detail.body"
    label.accessibilityLabel = detail
    label.accessibilityTraits = .staticText
    view.addSubview(label)

    NSLayoutConstraint.activate([
      back.leadingAnchor.constraint(equalTo: view.safeAreaLayoutGuide.leadingAnchor, constant: 160),
      back.topAnchor.constraint(equalTo: view.safeAreaLayoutGuide.topAnchor, constant: 16),
      label.leadingAnchor.constraint(equalTo: view.safeAreaLayoutGuide.leadingAnchor, constant: 160),
      label.trailingAnchor.constraint(
        equalTo: view.safeAreaLayoutGuide.trailingAnchor, constant: -160),
      label.topAnchor.constraint(equalTo: back.bottomAnchor, constant: 20),
    ])
  }

  override func viewWillAppear(_ animated: Bool) {
    super.viewWillAppear(animated)
    // Detail must own focus. Leaving the tab bar focused made Menu miss Back.
    tabBarController?.tabBar.isHidden = true
    navigationController?.setNavigationBarHidden(false, animated: animated)
  }

  override func viewWillDisappear(_ animated: Bool) {
    super.viewWillDisappear(animated)
    tabBarController?.tabBar.isHidden = false
  }

  override var preferredFocusEnvironments: [any UIFocusEnvironment] {
    [back]
  }

  @objc private func goBack() {
    navigationController?.popViewController(animated: true)
  }
}
