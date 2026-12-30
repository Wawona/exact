import UIKit

/// Stock Machines-style list: inset-grouped rows, focusable selection, detail push.
///
/// Seeds the same four catalog identities as frozen Wawona Exact product
/// (`4c0c672e` `apps/wawona-exact3` profiles): Apple Container, Desktop Linux,
/// Lab box, Travel laptop. No Native Shell / Relay / fastfetch product concepts.
final class MachinesListController: UITableViewController {
  private struct Row {
    let id: String
    let title: String
    let subtitle: String
    let summary: String
    let symbol: String
    let status: String
  }

  /// Canonical product catalog order (pinned first, then remaining).
  private let rows: [Row] = [
    Row(
      id: "apple-container",
      title: "Apple Container",
      subtitle: "Apple Container · bridge",
      summary:
        "Linux Wayland apps in Apple Container. Guest agent publishes the bridge socket; host presents toplevels.",
      symbol: "shippingbox",
      status: "Container"
    ),
    Row(
      id: "desk",
      title: "Desktop Linux",
      subtitle: "pairing helper · bridge",
      summary:
        "Trusted Linux desktop runs the pairing helper. Wayland guests stream over Wawona bridge.",
      symbol: "desktopcomputer",
      status: "Helper"
    ),
    Row(
      id: "laptop",
      title: "Travel laptop",
      subtitle: "wawona-bridge · socket",
      summary: "Direct bridge control socket on a remote host you already paired.",
      symbol: "laptopcomputer",
      status: "Bridge"
    ),
    Row(
      id: "lab",
      title: "Lab box",
      subtitle: "ssh · bridge advanced",
      summary: "Advanced: SSH reachability then bridge tunnel. Power users only.",
      symbol: "link",
      status: "SSH"
    ),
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
    // TV reading distance: prefer larger secondary line so subtitles stay visible.
    tableView.rowHeight = UITableView.automaticDimension
    tableView.estimatedRowHeight = 88
  }

  override func numberOfSections(in tableView: UITableView) -> Int { 1 }

  override func tableView(_ tableView: UITableView, numberOfRowsInSection section: Int) -> Int {
    rows.count
  }

  override func tableView(_ tableView: UITableView, titleForHeaderInSection section: Int) -> String? {
    "Configured"
  }

  override func tableView(_ tableView: UITableView, cellForRowAt indexPath: IndexPath)
    -> UITableViewCell
  {
    let cell = tableView.dequeueReusableCell(withIdentifier: "machine", for: indexPath)
    let row = rows[indexPath.row]
    var config = cell.defaultContentConfiguration()
    config.text = row.title
    config.secondaryText = "\(row.subtitle) · \(row.status)"
    config.image = UIImage(systemName: row.symbol)
    // Leave base colors unset; Focus Engine update handler below inverts for
    // the white focus plate (fixed .label stays light and blanks the row).
    config.textProperties.font = .preferredFont(forTextStyle: .headline)
    config.secondaryTextProperties.font = .preferredFont(forTextStyle: .subheadline)
    config.secondaryTextProperties.numberOfLines = 2
    config.imageProperties.preferredSymbolConfiguration = UIImage.SymbolConfiguration(
      textStyle: .title3)
    cell.contentConfiguration = config
    cell.accessoryType = .disclosureIndicator
    cell.accessibilityIdentifier = "machine.\(row.id)"
    cell.accessibilityLabel = "\(row.title), \(row.subtitle), \(row.status)"
    cell.configurationUpdateHandler = { cell, state in
      guard var next = cell.contentConfiguration as? UIListContentConfiguration else { return }
      next.textProperties.font = .preferredFont(forTextStyle: .headline)
      next.secondaryTextProperties.font = .preferredFont(forTextStyle: .subheadline)
      next.secondaryTextProperties.numberOfLines = 2
      if state.isFocused {
        next.textProperties.color = .black
        next.secondaryTextProperties.color = UIColor(white: 0.25, alpha: 1)
        next.imageProperties.tintColor = .black
      } else {
        next.textProperties.color = .white
        next.secondaryTextProperties.color = .lightGray
        next.imageProperties.tintColor = .white
      }
      cell.contentConfiguration = next
    }
    return cell
  }

  override func tableView(_ tableView: UITableView, didSelectRowAt indexPath: IndexPath) {
    let row = rows[indexPath.row]
    let detail = SelectionDetailController(
      titleText: row.title,
      detail: "\(row.subtitle)\n\(row.status)\n\n\(row.summary)"
    )
    navigationController?.pushViewController(detail, animated: true)
  }
}
