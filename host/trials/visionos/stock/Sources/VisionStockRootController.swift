import UIKit

/// Stock visionOS chrome: adaptive list + detail, hover (gaze) tracking, pinch/tap.
final class VisionStockRootController: UISplitViewController, UITableViewDelegate, UITableViewDataSource {
  private let machines = [
    ("Native Shell", "zsh · pty", "terminal"),
    ("Weston", "Wayland compositor", "rectangle.on.rectangle"),
    ("Relay VM", "Linux guest", "server.rack"),
  ]

  private let list = UITableViewController(style: .insetGrouped) // visionOS supports insetGrouped
  private let detail = UIViewController()
  private let detailLabel = UILabel()
  private let hoverBadge = UILabel()
  private var hoverPoint: CGPoint = .zero

  init() {
    super.init(style: .doubleColumn)
  }

  @available(*, unavailable)
  required init?(coder: NSCoder) {
    fatalError("init(coder:) has not been implemented")
  }

  override func viewDidLoad() {
    super.viewDidLoad()
    preferredDisplayMode = .oneBesideSecondary
    // presentsWithGesture is iOS/iPadOS-only; visionOS uses scene chrome.

    list.title = "Machines"
    list.tableView.dataSource = self
    list.tableView.delegate = self
    list.tableView.register(UITableViewCell.self, forCellReuseIdentifier: "machine")
    let listNav = UINavigationController(rootViewController: list)

    detail.view.backgroundColor = .systemBackground
    detailLabel.translatesAutoresizingMaskIntoConstraints = false
    detailLabel.numberOfLines = 0
    detailLabel.font = .preferredFont(forTextStyle: .title2)
    detailLabel.text = "Select a machine"
    detailLabel.accessibilityIdentifier = "vision.detail"
    detail.view.addSubview(detailLabel)

    hoverBadge.translatesAutoresizingMaskIntoConstraints = false
    hoverBadge.font = .preferredFont(forTextStyle: .footnote)
    hoverBadge.textColor = .secondaryLabel
    hoverBadge.text = "Gaze: —"
    hoverBadge.accessibilityIdentifier = "vision.hover"
    detail.view.addSubview(hoverBadge)

    NSLayoutConstraint.activate([
      detailLabel.leadingAnchor.constraint(equalTo: detail.view.safeAreaLayoutGuide.leadingAnchor, constant: 28),
      detailLabel.trailingAnchor.constraint(equalTo: detail.view.safeAreaLayoutGuide.trailingAnchor, constant: -28),
      detailLabel.topAnchor.constraint(equalTo: detail.view.safeAreaLayoutGuide.topAnchor, constant: 28),
      hoverBadge.leadingAnchor.constraint(equalTo: detailLabel.leadingAnchor),
      hoverBadge.topAnchor.constraint(equalTo: detailLabel.bottomAnchor, constant: 16),
    ])

    let hover = UIHoverGestureRecognizer(target: self, action: #selector(hoverChanged(_:)))
    detail.view.addGestureRecognizer(hover)

    let tap = UITapGestureRecognizer(target: self, action: #selector(pinched))
    detail.view.addGestureRecognizer(tap)

    let detailNav = UINavigationController(rootViewController: detail)
    detail.title = "Detail"

    setViewController(listNav, for: .primary)
    setViewController(detailNav, for: .secondary)

    if #available(visionOS 1.0, *) {
      // Ornament-style trailing chrome when the API is present.
      let ornament = UIBarButtonItem(systemItem: .organize)
      ornament.accessibilityLabel = "Ornament tools"
      detail.navigationItem.rightBarButtonItem = ornament
    }
  }

  func tableView(_ tableView: UITableView, numberOfRowsInSection section: Int) -> Int {
    machines.count
  }

  func tableView(_ tableView: UITableView, cellForRowAt indexPath: IndexPath) -> UITableViewCell {
    let cell = tableView.dequeueReusableCell(withIdentifier: "machine", for: indexPath)
    let row = machines[indexPath.row]
    var config = cell.defaultContentConfiguration()
    config.text = row.0
    config.secondaryText = row.1
    config.image = UIImage(systemName: row.2)
    cell.contentConfiguration = config
    cell.accessibilityIdentifier = "vision.machine.\(indexPath.row)"
    return cell
  }

  func tableView(_ tableView: UITableView, didSelectRowAt indexPath: IndexPath) {
    let row = machines[indexPath.row]
    detailLabel.text = "\(row.0)\n\(row.1)"
    showDetailViewController(detail.navigationController ?? detail, sender: self)
  }

  @objc private func hoverChanged(_ gesture: UIHoverGestureRecognizer) {
    hoverPoint = gesture.location(in: detail.view)
    hoverBadge.text = String(format: "Gaze: %.0f, %.0f", hoverPoint.x, hoverPoint.y)
  }

  @objc private func pinched() {
    hoverBadge.text = String(
      format: "Gaze: %.0f, %.0f · pinch/tap", hoverPoint.x, hoverPoint.y)
  }
}
