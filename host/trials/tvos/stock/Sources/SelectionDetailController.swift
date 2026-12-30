import UIKit

/// Stock detail after list / search selection: thumbnail, one metadata line, actions.
final class SelectionDetailController: UIViewController {
  private let machineId: String?
  private let titleText: String
  private let detail: String
  private let symbol: String
  private let back = UIButton(type: .system)
  private let pin = UIButton(type: .system)
  private let edit = UIButton(type: .system)
  private let open = UIButton(type: .system)
  private let titleLabel = UILabel()
  private let body = UILabel()

  init(machine: StockMachine) {
    self.machineId = machine.id
    self.titleText = machine.title
    self.detail = "\(machine.subtitle) · \(machine.session)\n\n\(machine.summary)"
    self.symbol = machine.symbol
    super.init(nibName: nil, bundle: nil)
  }

  init(titleText: String, detail: String, symbol: String = "gearshape") {
    self.machineId = nil
    self.titleText = titleText
    self.detail = detail
    self.symbol = symbol
    super.init(nibName: nil, bundle: nil)
  }

  @available(*, unavailable)
  required init?(coder: NSCoder) {
    fatalError("init(coder:) has not been implemented")
  }

  override func viewDidLoad() {
    super.viewDidLoad()
    view.accessibilityIdentifier = "detail.screen"
    view.backgroundColor = .black

    let thumb = UIImageView(image: UIImage(systemName: symbol))
    thumb.translatesAutoresizingMaskIntoConstraints = false
    thumb.tintColor = .white
    thumb.contentMode = .scaleAspectFit
    thumb.accessibilityIdentifier = "detail.thumb"
    thumb.isAccessibilityElement = true
    thumb.accessibilityLabel = titleText
    view.addSubview(thumb)

    titleLabel.translatesAutoresizingMaskIntoConstraints = false
    titleLabel.text = titleText
    titleLabel.textColor = .white
    titleLabel.font = .preferredFont(forTextStyle: .title2)
    titleLabel.accessibilityIdentifier = "detail.title"
    titleLabel.isAccessibilityElement = true
    view.addSubview(titleLabel)

    body.translatesAutoresizingMaskIntoConstraints = false
    body.text = detail
    body.textColor = .white
    body.numberOfLines = 0
    body.font = .preferredFont(forTextStyle: .body)
    body.isAccessibilityElement = true
    body.accessibilityIdentifier = "detail.body"
    body.accessibilityLabel = detail
    body.accessibilityTraits = .staticText
    view.addSubview(body)

    configure(back, title: "Back", id: "detail.back")
    back.addTarget(self, action: #selector(goBack), for: .primaryActionTriggered)
    configure(pin, title: pinTitle(), id: "detail.pin")
    pin.addTarget(self, action: #selector(pinTapped), for: .primaryActionTriggered)
    configure(edit, title: "Edit", id: "detail.edit")
    edit.addTarget(self, action: #selector(editTapped), for: .primaryActionTriggered)
    configure(open, title: "Open", id: "detail.open")
    open.addTarget(self, action: #selector(openTapped), for: .primaryActionTriggered)

    // Keep Back in the action row, and keep that row above the list so a
    // geometric pop does not land on Travel laptop.
    let actions = UIStackView(
      arrangedSubviews: machineId == nil ? [back] : [back, pin, edit, open])
    actions.axis = .horizontal
    actions.spacing = 24
    actions.translatesAutoresizingMaskIntoConstraints = false
    view.addSubview(actions)

    NSLayoutConstraint.activate([
      actions.leadingAnchor.constraint(
        equalTo: view.leadingAnchor, constant: StockTVChrome.listInset),
      actions.topAnchor.constraint(equalTo: view.safeAreaLayoutGuide.topAnchor, constant: 16),
      thumb.leadingAnchor.constraint(equalTo: actions.leadingAnchor),
      thumb.topAnchor.constraint(equalTo: actions.bottomAnchor, constant: 28),
      thumb.widthAnchor.constraint(equalToConstant: 96),
      thumb.heightAnchor.constraint(equalToConstant: 96),
      titleLabel.leadingAnchor.constraint(equalTo: thumb.trailingAnchor, constant: 28),
      titleLabel.trailingAnchor.constraint(
        equalTo: view.trailingAnchor, constant: -StockTVChrome.listInset),
      titleLabel.topAnchor.constraint(equalTo: thumb.topAnchor, constant: 8),
      body.leadingAnchor.constraint(equalTo: thumb.leadingAnchor),
      body.trailingAnchor.constraint(equalTo: titleLabel.trailingAnchor),
      body.topAnchor.constraint(equalTo: thumb.bottomAnchor, constant: 20),
    ])
  }

  override func viewWillAppear(_ animated: Bool) {
    super.viewWillAppear(animated)
    tabBarController?.tabBar.isHidden = true
    navigationController?.setNavigationBarHidden(true, animated: animated)
    refreshFromCatalog()
  }

  override func viewWillDisappear(_ animated: Bool) {
    super.viewWillDisappear(animated)
    tabBarController?.tabBar.isHidden = false
  }

  override var preferredFocusEnvironments: [any UIFocusEnvironment] {
    [back]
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

  private func pinTitle() -> String {
    guard let machineId, let row = StockMachineCatalog.shared.machine(id: machineId) else {
      return "Pin"
    }
    return row.pinned ? "Unpin" : "Pin"
  }

  private func refreshFromCatalog() {
    guard let machineId, let row = StockMachineCatalog.shared.machine(id: machineId) else { return }
    titleLabel.text = row.title
    pin.setTitle(pinTitle(), for: .normal)
    pin.accessibilityLabel = pinTitle()
  }

  @objc private func goBack() {
    navigationController?.popViewController(animated: true)
  }

  @objc private func pinTapped() {
    guard let machineId else { return }
    StockMachineCatalog.shared.togglePin(id: machineId)
    refreshFromCatalog()
  }

  @objc private func editTapped() {
    guard let machineId else { return }
    StockMachineCatalog.shared.markEdited(id: machineId)
    refreshFromCatalog()
  }

  @objc private func openTapped() {
    body.text = detail + "\n\nOpen is a stock lab action. No product session starts."
    body.accessibilityLabel = body.text
  }
}
