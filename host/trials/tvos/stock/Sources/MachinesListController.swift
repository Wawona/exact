import UIKit

/// Stock Machines-style list: inset-grouped rows, focusable selection, detail push.
final class MachinesListController: UITableViewController {
  private struct Row {
    let title: String
    let subtitle: String
    let symbol: String
  }

  private let rows: [Row] = [
    Row(title: "Native Shell", subtitle: "zsh · pty", symbol: "terminal"),
    Row(title: "Weston", subtitle: "Wayland compositor", symbol: "rectangle.on.rectangle"),
    Row(title: "Relay VM", subtitle: "Linux guest", symbol: "server.rack"),
    Row(title: "fastfetch", subtitle: "Bundled client", symbol: "info.circle"),
  ]

  init() {
    // tvOS: .grouped is the stock style (.insetGrouped is iOS-only).
    super.init(style: .grouped)
  }

  @available(*, unavailable)
  required init?(coder: NSCoder) {
    fatalError("init(coder:) has not been implemented")
  }

  override func viewDidLoad() {
    super.viewDidLoad()
    title = "Machines"
    tableView.register(UITableViewCell.self, forCellReuseIdentifier: "machine")
    tableView.remembersLastFocusedIndexPath = true
  }

  override func numberOfSections(in tableView: UITableView) -> Int { 1 }

  override func tableView(_ tableView: UITableView, numberOfRowsInSection section: Int) -> Int {
    rows.count
  }

  override func tableView(_ tableView: UITableView, titleForHeaderInSection section: Int) -> String? {
    "Configured"
  }

  override func tableView(_ tableView: UITableView, cellForRowAt indexPath: IndexPath) -> UITableViewCell {
    let cell = tableView.dequeueReusableCell(withIdentifier: "machine", for: indexPath)
    let row = rows[indexPath.row]
    var config = cell.defaultContentConfiguration()
    config.text = row.title
    config.secondaryText = row.subtitle
    config.image = UIImage(systemName: row.symbol)
    config.secondaryTextProperties.color = .secondaryLabel
    cell.contentConfiguration = config
    cell.accessoryType = .disclosureIndicator
    cell.accessibilityIdentifier = "machine.\(indexPath.row)"
    return cell
  }

  override func tableView(_ tableView: UITableView, didSelectRowAt indexPath: IndexPath) {
    let row = rows[indexPath.row]
    let detail = SelectionDetailController(titleText: row.title, detail: row.subtitle)
    navigationController?.pushViewController(detail, animated: true)
  }
}
