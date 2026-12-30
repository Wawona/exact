import UIKit

/// Stock Add example. Confirms a disposable Guest box fixture.
final class AddMachineController: UIViewController {
  var onAdd: (() -> Void)?
  private let confirm = UIButton(type: .system)
  private let back = UIButton(type: .system)

  override func viewDidLoad() {
    super.viewDidLoad()
    title = "Add machine"
    view.backgroundColor = .black
    view.accessibilityIdentifier = "machines.add.screen"

    let thumb = UIImageView(image: UIImage(systemName: "plus.rectangle.on.rectangle"))
    thumb.translatesAutoresizingMaskIntoConstraints = false
    thumb.tintColor = .white
    thumb.accessibilityIdentifier = "detail.thumb"
    thumb.isAccessibilityElement = true
    thumb.accessibilityLabel = "Add machine"
    view.addSubview(thumb)

    let body = UILabel()
    body.translatesAutoresizingMaskIntoConstraints = false
    body.text = "Adds Guest box to this lab fixture. The canonical four stay the seed."
    body.textColor = .white
    body.numberOfLines = 0
    body.font = .preferredFont(forTextStyle: .body)
    body.accessibilityIdentifier = "detail.body"
    view.addSubview(body)

    configure(confirm, title: "Add Guest box", id: "machines.add.confirm")
    confirm.addTarget(self, action: #selector(confirmTapped), for: .primaryActionTriggered)
    configure(back, title: "Back", id: "detail.back")
    back.addTarget(self, action: #selector(goBack), for: .primaryActionTriggered)
    view.addSubview(confirm)
    view.addSubview(back)

    NSLayoutConstraint.activate([
      thumb.leadingAnchor.constraint(
        equalTo: view.leadingAnchor, constant: StockTVChrome.listInset),
      thumb.topAnchor.constraint(equalTo: view.safeAreaLayoutGuide.topAnchor, constant: 24),
      thumb.widthAnchor.constraint(equalToConstant: 72),
      thumb.heightAnchor.constraint(equalToConstant: 72),
      body.leadingAnchor.constraint(equalTo: thumb.trailingAnchor, constant: 24),
      body.trailingAnchor.constraint(
        equalTo: view.trailingAnchor, constant: -StockTVChrome.listInset),
      body.centerYAnchor.constraint(equalTo: thumb.centerYAnchor),
      confirm.leadingAnchor.constraint(equalTo: thumb.leadingAnchor),
      confirm.topAnchor.constraint(equalTo: thumb.bottomAnchor, constant: 28),
      back.leadingAnchor.constraint(equalTo: confirm.trailingAnchor, constant: 24),
      back.centerYAnchor.constraint(equalTo: confirm.centerYAnchor),
    ])
  }

  override func viewWillAppear(_ animated: Bool) {
    super.viewWillAppear(animated)
    tabBarController?.tabBar.isHidden = true
    navigationController?.setNavigationBarHidden(true, animated: animated)
  }

  override func viewWillDisappear(_ animated: Bool) {
    super.viewWillDisappear(animated)
    tabBarController?.tabBar.isHidden = false
  }

  override var preferredFocusEnvironments: [any UIFocusEnvironment] {
    [confirm]
  }

  private func configure(_ button: UIButton, title: String, id: String) {
    button.translatesAutoresizingMaskIntoConstraints = false
    button.setTitle(title, for: .normal)
    button.setTitleColor(.white, for: .normal)
    button.setTitleColor(.black, for: .focused)
    button.accessibilityIdentifier = id
    button.accessibilityLabel = title
    button.isAccessibilityElement = true
  }

  @objc private func confirmTapped() {
    onAdd?()
    navigationController?.popViewController(animated: true)
  }

  @objc private func goBack() {
    navigationController?.popViewController(animated: true)
  }
}
