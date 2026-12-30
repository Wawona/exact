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
    navigationItem.titleView = StockTVChrome.compactTitleView("Machines")
    StockTVChrome.applyNavChrome(navigationController)
    StockTVChrome.tightenTable(tableView)
    tableView.register(UITableViewCell.self, forCellReuseIdentifier: "machine")
    tableView.remembersLastFocusedIndexPath = true
  }

  override func viewWillAppear(_ animated: Bool) {
    super.viewWillAppear(animated)
    StockTVChrome.applyNavChrome(navigationController)
  }

  override func numberOfSections(in tableView: UITableView) -> Int { 1 }

  override func tableView(_ tableView: UITableView, numberOfRowsInSection section: Int) -> Int {
    rows.count
  }

  override func tableView(_ tableView: UITableView, viewForHeaderInSection section: Int) -> UIView? {
    StockTVChrome.sectionHeader(title: "Configured", width: tableView.bounds.width)
  }

  override func tableView(_ tableView: UITableView, heightForHeaderInSection section: Int) -> CGFloat {
    36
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
    config.imageProperties.preferredSymbolConfiguration = UIImage.SymbolConfiguration(
      textStyle: .body)
    config.directionalLayoutMargins = NSDirectionalEdgeInsets(
      top: 10, leading: 16, bottom: 10, trailing: 16)
    let disclosure = StockTVChrome.disclosureAccessory()
    cell.accessoryView = disclosure
    cell.accessoryType = .none
    cell.accessibilityIdentifier = "machine.\(row.id)"
    cell.accessibilityLabel = "\(row.title), \(row.subtitle), \(row.status)"
    StockTVChrome.applyFocusColors(to: &config, focused: false, accessory: disclosure)
    cell.contentConfiguration = config
    cell.configurationUpdateHandler = { cell, state in
      guard var next = cell.contentConfiguration as? UIListContentConfiguration else { return }
      StockTVChrome.applyFocusColors(
        to: &next, focused: state.isFocused, accessory: cell.accessoryView as? UIImageView)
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
