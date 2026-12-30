import UIKit

/// Stock Machines-style list: grouped rows, focusable selection, detail push.
///
/// Seeds the same four catalog identities as frozen Wawona Exact product
/// (`4c0c672e` `apps/wawona-exact3` profiles): Apple Container, Desktop Linux,
/// Lab box, Travel laptop. No Native Shell / Relay / fastfetch product concepts.
///
/// Add / Sort / Pin sit above the table, not in `tableHeaderView`, so Up from
/// the toolbar can reach the tvOS tab bar.
final class MachinesListController: UIViewController, UITableViewDelegate, UITableViewDataSource {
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

  private enum SortMode: String {
    case pinned
    case name
  }

  /// Canonical product catalog. Pin + session + tag are stock Machines chrome.
  private var rows: [Row] = [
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

  private var sortMode: SortMode = .pinned
  private var lastMachineId: String = "apple-container"
  private let defaults = UserDefaults.standard
  private let tableView = StockTVChrome.FocusTableView(frame: .zero, style: .grouped)
  private let addButton = StockTVChrome.toolbarButton(title: "Add", id: "machines.add")
  private let sortButton = StockTVChrome.toolbarButton(title: "Sort: Pinned", id: "machines.sort")
  private let pinButton = StockTVChrome.toolbarButton(title: "Pin focused", id: "machines.pin")
  private let tabFocusGuide = UIFocusGuide()

  override func viewDidLoad() {
    super.viewDidLoad()
    title = "Machines"
    view.backgroundColor = .black
    restorePrefs()
    applySort()
    refreshSortTitle()

    addButton.addTarget(self, action: #selector(addTapped), for: .primaryActionTriggered)
    sortButton.addTarget(self, action: #selector(sortTapped), for: .primaryActionTriggered)
    pinButton.addTarget(self, action: #selector(pinTapped), for: .primaryActionTriggered)

    let stack = UIStackView(arrangedSubviews: [addButton, sortButton, pinButton])
    stack.axis = .horizontal
    stack.spacing = 24
    stack.translatesAutoresizingMaskIntoConstraints = false

    let configured = UILabel()
    configured.translatesAutoresizingMaskIntoConstraints = false
    configured.text = "CONFIGURED"
    configured.font = .preferredFont(forTextStyle: .footnote)
    configured.textColor = StockTVChrome.headerOnBlack
    configured.accessibilityTraits = .header

    tableView.translatesAutoresizingMaskIntoConstraints = false
    StockTVChrome.tightenTable(tableView)
    tableView.register(UITableViewCell.self, forCellReuseIdentifier: "machine")
    tableView.remembersLastFocusedIndexPath = false
    tableView.accessibilityIdentifier = "machines.list"
    tableView.isAccessibilityElement = false
    tableView.delegate = self
    tableView.dataSource = self

    view.addSubview(stack)
    view.addSubview(configured)
    view.addSubview(tableView)
    view.addLayoutGuide(tabFocusGuide)
    NSLayoutConstraint.activate([
      stack.leadingAnchor.constraint(equalTo: view.leadingAnchor, constant: 168),
      stack.topAnchor.constraint(equalTo: view.safeAreaLayoutGuide.topAnchor, constant: 8),
      configured.leadingAnchor.constraint(equalTo: view.leadingAnchor, constant: 176),
      configured.topAnchor.constraint(equalTo: stack.bottomAnchor, constant: 10),
      tableView.topAnchor.constraint(equalTo: configured.bottomAnchor, constant: 4),
      tableView.leadingAnchor.constraint(equalTo: view.leadingAnchor),
      tableView.trailingAnchor.constraint(equalTo: view.trailingAnchor),
      tableView.bottomAnchor.constraint(equalTo: view.bottomAnchor),
      tabFocusGuide.leadingAnchor.constraint(equalTo: view.leadingAnchor),
      tabFocusGuide.trailingAnchor.constraint(equalTo: view.trailingAnchor),
      tabFocusGuide.bottomAnchor.constraint(equalTo: stack.topAnchor),
      tabFocusGuide.heightAnchor.constraint(equalToConstant: 24),
    ])
  }

  override func viewDidAppear(_ animated: Bool) {
    super.viewDidAppear(animated)
    if let tabBar = tabBarController?.tabBar {
      tabFocusGuide.preferredFocusEnvironments = [tabBar]
    }
  }

  override var preferredFocusEnvironments: [any UIFocusEnvironment] {
    if let cell = tableView.cellForRow(at: IndexPath(row: 0, section: 0)) {
      return [cell]
    }
    return [tableView]
  }

  override func viewWillAppear(_ animated: Bool) {
    super.viewWillAppear(animated)
    // Tab bar already names this screen. Compact hidden bar keeps first-row
    // density; remote Up still reaches the tab bar from the toolbar.
    navigationController?.setNavigationBarHidden(true, animated: animated)
  }

  private func restorePrefs() {
    if let raw = defaults.string(forKey: "stock.machines.sort"),
      let mode = SortMode(rawValue: raw)
    {
      sortMode = mode
    }
    let pinned = Set(defaults.stringArray(forKey: "stock.machines.pinned") ?? ["apple-container"])
    for i in rows.indices {
      rows[i].pinned = pinned.contains(rows[i].id)
    }
  }

  private func persistPrefs() {
    defaults.set(sortMode.rawValue, forKey: "stock.machines.sort")
    defaults.set(rows.filter(\.pinned).map(\.id), forKey: "stock.machines.pinned")
  }

  private func applySort() {
    switch sortMode {
    case .pinned:
      rows.sort { lhs, rhs in
        if lhs.pinned != rhs.pinned { return lhs.pinned && !rhs.pinned }
        return canonicalIndex(lhs.id) < canonicalIndex(rhs.id)
      }
    case .name:
      rows.sort { $0.title.localizedCaseInsensitiveCompare($1.title) == .orderedAscending }
    }
  }

  private func canonicalIndex(_ id: String) -> Int {
    ["apple-container", "desk", "laptop", "lab"].firstIndex(of: id) ?? 99
  }

  private func refreshSortTitle() {
    let title = sortMode == .pinned ? "Sort: Pinned" : "Sort: Name"
    sortButton.setTitle(title, for: .normal)
    sortButton.accessibilityLabel = title
  }

  @objc private func addTapped() {
    navigationController?.pushViewController(
      SelectionDetailController(
        titleText: "Add machine",
        detail: "Stock Add flow. Pair a bridge host, then it appears under Configured."
      ),
      animated: true
    )
  }

  @objc private func sortTapped() {
    sortMode = sortMode == .pinned ? .name : .pinned
    applySort()
    persistPrefs()
    refreshSortTitle()
    tableView.reloadData()
  }

  @objc private func pinTapped() {
    let focused = tableView.visibleCells.first { $0.isFocused }
    let index: Int
    if let focused, let ip = tableView.indexPath(for: focused) {
      index = ip.row
    } else if let found = rows.firstIndex(where: { $0.id == lastMachineId }) {
      index = found
    } else {
      index = 0
    }
    guard rows.indices.contains(index) else { return }
    lastMachineId = rows[index].id
    rows[index].pinned.toggle()
    persistPrefs()
    applySort()
    tableView.reloadData()
  }

  func tableView(
    _ tableView: UITableView, didUpdateFocusIn context: UITableViewFocusUpdateContext,
    with coordinator: UIFocusAnimationCoordinator
  ) {
    if let path = context.nextFocusedIndexPath, rows.indices.contains(path.row) {
      lastMachineId = rows[path.row].id
    }
  }

  func numberOfSections(in tableView: UITableView) -> Int { 1 }

  func tableView(_ tableView: UITableView, numberOfRowsInSection section: Int) -> Int {
    rows.count
  }

  func tableView(_ tableView: UITableView, heightForHeaderInSection section: Int) -> CGFloat {
    0.01
  }

  func tableView(_ tableView: UITableView, cellForRowAt indexPath: IndexPath) -> UITableViewCell {
    let cell = tableView.dequeueReusableCell(withIdentifier: "machine", for: indexPath)
    let row = rows[indexPath.row]
    var config = cell.defaultContentConfiguration()
    config.text = row.pinned ? "\(row.title)  ·  Pinned" : row.title
    config.secondaryText =
      "\(row.subtitle) · \(row.status) · \(row.tag) · \(row.session)"
    config.image = UIImage(systemName: row.symbol)
    config.imageProperties.preferredSymbolConfiguration = UIImage.SymbolConfiguration(
      textStyle: .body)
    config.directionalLayoutMargins = NSDirectionalEdgeInsets(
      top: 8, leading: 16, bottom: 8, trailing: 16)
    let disclosure = StockTVChrome.disclosureAccessory()
    cell.accessoryView = disclosure
    cell.accessoryType = .none
    cell.isAccessibilityElement = true
    cell.accessibilityIdentifier = "machine.\(row.id)"
    cell.accessibilityLabel =
      "\(row.title), \(row.subtitle), \(row.status), tag \(row.tag), session \(row.session)"
      + (row.pinned ? ", pinned" : "")
    cell.accessibilityTraits = .button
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

  func tableView(_ tableView: UITableView, didSelectRowAt indexPath: IndexPath) {
    let row = rows[indexPath.row]
    let detail = SelectionDetailController(
      titleText: row.title,
      detail:
        "\(row.subtitle)\n\(row.status) · \(row.tag) · \(row.session)"
        + (row.pinned ? " · pinned" : "")
        + "\n\n\(row.summary)"
    )
    navigationController?.pushViewController(detail, animated: true)
  }
}
