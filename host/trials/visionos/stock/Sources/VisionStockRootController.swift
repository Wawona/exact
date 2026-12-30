import UIKit

/// Stock visionOS chrome: adaptive list + detail, hover (gaze) tracking, pinch/tap.
///
/// Seeds the same four catalog identities as frozen Wawona Exact product
/// (`4c0c672e` profiles). No Native Shell / Relay / fastfetch product concepts.
final class VisionStockRootController: UISplitViewController, UITableViewDelegate, UITableViewDataSource {
  private struct Row {
    let id: String
    let title: String
    let subtitle: String
    let summary: String
    let symbol: String
    let status: String
    let tag: String
    let session: String
    var pinned: Bool
  }

  private var machines: [Row] = [
    Row(
      id: "apple-container",
      title: "Apple Container",
      subtitle: "Apple Container · bridge",
      summary:
        "Linux Wayland apps in Apple Container. Guest agent publishes the bridge socket; host presents toplevels.",
      symbol: "shippingbox",
      status: "Container",
      tag: "lab",
      session: "Idle",
      pinned: true
    ),
    Row(
      id: "desk",
      title: "Desktop Linux",
      subtitle: "pairing helper · bridge",
      summary:
        "Trusted Linux desktop runs the pairing helper. Wayland guests stream over Wawona bridge.",
      symbol: "desktopcomputer",
      status: "Helper",
      tag: "desktop",
      session: "Connected",
      pinned: false
    ),
    Row(
      id: "laptop",
      title: "Travel laptop",
      subtitle: "wawona-bridge · socket",
      summary: "Direct bridge control socket on a remote host you already paired.",
      symbol: "laptopcomputer",
      status: "Bridge",
      tag: "travel",
      session: "Idle",
      pinned: false
    ),
    Row(
      id: "lab",
      title: "Lab box",
      subtitle: "ssh · bridge advanced",
      summary: "Advanced: SSH reachability then bridge tunnel. Power users only.",
      symbol: "link",
      status: "SSH",
      tag: "lab",
      session: "Offline",
      pinned: false
    ),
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
    list.view.backgroundColor = .systemBackground
    list.tableView.backgroundColor = .systemBackground
    list.tableView.dataSource = self
    list.tableView.delegate = self
    list.tableView.register(UITableViewCell.self, forCellReuseIdentifier: "machine")
    list.tableView.rowHeight = UITableView.automaticDimension
    list.tableView.estimatedRowHeight = 72
    let listNav = UINavigationController(rootViewController: list)

    detail.view.backgroundColor = .systemBackground
    detailLabel.translatesAutoresizingMaskIntoConstraints = false
    detailLabel.numberOfLines = 0
    detailLabel.font = .preferredFont(forTextStyle: .title2)
    detailLabel.textColor = .label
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

  func tableView(_ tableView: UITableView, titleForHeaderInSection section: Int) -> String? {
    "Configured"
  }

  func tableView(_ tableView: UITableView, cellForRowAt indexPath: IndexPath) -> UITableViewCell {
    let cell = tableView.dequeueReusableCell(withIdentifier: "machine", for: indexPath)
    let row = machines[indexPath.row]
    var config = cell.defaultContentConfiguration()
    config.text = row.pinned ? "\(row.title)  ·  Pinned" : row.title
    config.secondaryText = "\(row.subtitle) · \(row.status) · \(row.tag) · \(row.session)"
    config.image = UIImage(systemName: row.symbol)
    config.textProperties.color = .label
    config.textProperties.font = .preferredFont(forTextStyle: .headline)
    config.secondaryTextProperties.color = .secondaryLabel
    config.secondaryTextProperties.font = .preferredFont(forTextStyle: .subheadline)
    config.secondaryTextProperties.numberOfLines = 2
    config.imageProperties.tintColor = .label
    cell.contentConfiguration = config
    cell.backgroundColor = .secondarySystemBackground
    cell.isAccessibilityElement = true
    cell.accessibilityIdentifier = "vision.machine.\(row.id)"
    cell.accessibilityLabel =
      "\(row.title), \(row.subtitle), \(row.status), tag \(row.tag), session \(row.session)"
      + (row.pinned ? ", pinned" : "")
    return cell
  }

  func tableView(_ tableView: UITableView, didSelectRowAt indexPath: IndexPath) {
    let row = machines[indexPath.row]
    detailLabel.text = "\(row.title)\n\(row.subtitle) · \(row.status)\n\n\(row.summary)"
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
