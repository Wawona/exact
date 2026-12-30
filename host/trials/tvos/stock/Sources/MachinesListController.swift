import UIKit

/// Stock Machines list. Canonical four plus optional Guest box fixture.
/// Add / Sort / Pin sit above the table so Up can still reach the tab bar.
final class MachinesListController: UIViewController, UITableViewDelegate, UITableViewDataSource {
  private let catalog = StockMachineCatalog.shared
  /// Last row the remote focused. Pin uses this.
  private var lastMachineId: String = "apple-container"
  /// Row to restore after a push. Focus updates must not overwrite this.
  private var restoreMachineId: String = "apple-container"
  private var restoringFocus = false
  private var pendingRestore = false
  private var restoreGeneration = 0
  private let tableView = StockTVChrome.FocusTableView(frame: .zero, style: .plain)
  private let addButton = StockTVChrome.toolbarButton(title: "Add", id: "machines.add")
  private let sortButton = StockTVChrome.toolbarButton(title: "Sort: Pinned", id: "machines.sort")
  private let pinButton = StockTVChrome.toolbarButton(title: "Pin focused", id: "machines.pin")
  private let tabFocusGuide = UIFocusGuide()

  private var rows: [StockMachine] { catalog.rows }

  override func viewDidLoad() {
    super.viewDidLoad()
    title = "Machines"
    view.backgroundColor = .black
    refreshSortTitle()

    addButton.addTarget(self, action: #selector(addTapped), for: .primaryActionTriggered)
    sortButton.addTarget(self, action: #selector(sortTapped), for: .primaryActionTriggered)
    pinButton.addTarget(self, action: #selector(pinTapped), for: .primaryActionTriggered)

    let stack = UIStackView(arrangedSubviews: [addButton, sortButton, pinButton])
    stack.axis = .horizontal
    stack.spacing = 20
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
    tableView.remembersLastFocusedIndexPath = true
    tableView.accessibilityIdentifier = "machines.list"
    tableView.accessibilityValue = restoreMachineId
    restoresFocusAfterTransition = false
    tableView.isAccessibilityElement = false
    tableView.delegate = self
    tableView.dataSource = self
    tableView.rowHeight = 84

    view.addSubview(stack)
    view.addSubview(configured)
    view.addSubview(tableView)
    view.addLayoutGuide(tabFocusGuide)
    let inset = StockTVChrome.listInset
    NSLayoutConstraint.activate([
      stack.leadingAnchor.constraint(equalTo: view.leadingAnchor, constant: inset),
      stack.topAnchor.constraint(equalTo: view.safeAreaLayoutGuide.topAnchor, constant: -6),
      configured.leadingAnchor.constraint(equalTo: view.leadingAnchor, constant: inset),
      configured.topAnchor.constraint(equalTo: stack.bottomAnchor, constant: 2),
      tableView.topAnchor.constraint(equalTo: configured.bottomAnchor, constant: 0),
      tableView.leadingAnchor.constraint(equalTo: view.leadingAnchor),
      tableView.trailingAnchor.constraint(equalTo: view.trailingAnchor),
      tableView.bottomAnchor.constraint(equalTo: view.bottomAnchor),
      tabFocusGuide.leadingAnchor.constraint(equalTo: view.leadingAnchor),
      tabFocusGuide.trailingAnchor.constraint(equalTo: view.trailingAnchor),
      tabFocusGuide.bottomAnchor.constraint(equalTo: stack.topAnchor),
      tabFocusGuide.heightAnchor.constraint(equalToConstant: 16),
    ])
  }

  override func viewDidAppear(_ animated: Bool) {
    super.viewDidAppear(animated)
    if let tabBar = tabBarController?.tabBar {
      tabFocusGuide.preferredFocusEnvironments = [tabBar]
    }
    tableView.accessibilityValue = restoreMachineId
    if pendingRestore {
      pendingRestore = false
      beginFocusRestore()
    }
  }

  private func beginFocusRestore() {
    restoreGeneration += 1
    let generation = restoreGeneration
    restoringFocus = true
    // Pop can land on the row under the detail control. Keep asking for the
    // selected row until that cell owns focus or the transition has settled.
    for delay in [0.0, 0.05, 0.12, 0.25, 0.4, 0.6, 0.85] as [TimeInterval] {
      DispatchQueue.main.asyncAfter(deadline: .now() + delay) { [weak self] in
        guard let self, self.restoreGeneration == generation else { return }
        self.restoreMachineFocus()
        if self.restoredCellIsFocused() {
          self.restoringFocus = false
        }
      }
    }
    DispatchQueue.main.asyncAfter(deadline: .now() + 1.1) { [weak self] in
      guard let self, self.restoreGeneration == generation else { return }
      self.restoringFocus = false
    }
  }

  private func restoredCellIsFocused() -> Bool {
    guard
      let index = rows.firstIndex(where: { $0.id == restoreMachineId }),
      let cell = tableView.cellForRow(at: IndexPath(row: index, section: 0))
    else { return false }
    return cell.isFocused
  }

  private func restoreMachineFocus() {
    tableView.layoutIfNeeded()
    setNeedsFocusUpdate()
    updateFocusIfNeeded()
    guard
      let index = rows.firstIndex(where: { $0.id == restoreMachineId }),
      let cell = tableView.cellForRow(at: IndexPath(row: index, section: 0))
    else { return }
    if cell.isFocused { return }
    if let system = UIFocusSystem.focusSystem(for: cell) {
      system.requestFocusUpdate(to: cell)
      system.updateFocusIfNeeded()
    }
  }

  override var preferredFocusEnvironments: [any UIFocusEnvironment] {
    if let index = rows.firstIndex(where: { $0.id == restoreMachineId }),
      let cell = tableView.cellForRow(at: IndexPath(row: index, section: 0))
    {
      return [cell]
    }
    if let cell = tableView.cellForRow(at: IndexPath(row: 0, section: 0)) {
      return [cell]
    }
    return [tableView]
  }

  override func viewWillAppear(_ animated: Bool) {
    super.viewWillAppear(animated)
    navigationController?.setNavigationBarHidden(true, animated: animated)
    catalog.reload()
    refreshSortTitle()
    if pendingRestore {
      restoringFocus = true
    }
    tableView.reloadData()
    setNeedsFocusUpdate()
  }

  private func refreshSortTitle() {
    let title = catalog.sortMode == .pinned ? "Sort: Pinned" : "Sort: Name"
    sortButton.setTitle(title, for: .normal)
    sortButton.accessibilityLabel = title
  }

  @objc private func addTapped() {
    let add = AddMachineController()
    add.onAdd = { [weak self] in
      self?.catalog.addGuest()
      self?.restoreMachineId = "guest-box"
      self?.lastMachineId = "guest-box"
      self?.pendingRestore = true
      self?.tableView.reloadData()
    }
    pendingRestore = true
    navigationController?.pushViewController(add, animated: true)
  }

  @objc private func sortTapped() {
    catalog.setSort(catalog.sortMode == .pinned ? .name : .pinned)
    refreshSortTitle()
    tableView.reloadData()
  }

  @objc private func pinTapped() {
    let focused = tableView.visibleCells.first { $0.isFocused }
    let id: String
    if let focused, let ip = tableView.indexPath(for: focused), rows.indices.contains(ip.row) {
      id = rows[ip.row].id
    } else {
      id = lastMachineId
    }
    lastMachineId = id
    restoreMachineId = id
    catalog.togglePin(id: id)
    tableView.reloadData()
    restoreMachineFocus()
  }

  func tableView(
    _ tableView: UITableView, didUpdateFocusIn context: UITableViewFocusUpdateContext,
    with coordinator: UIFocusAnimationCoordinator
  ) {
    if restoringFocus {
      if let path = context.nextFocusedIndexPath, rows.indices.contains(path.row),
        rows[path.row].id != restoreMachineId
      {
        restoreMachineFocus()
      }
      return
    }
    if let path = context.nextFocusedIndexPath, rows.indices.contains(path.row) {
      lastMachineId = rows[path.row].id
      restoreMachineId = lastMachineId
    }
  }

  func indexPathForPreferredFocusedView(in tableView: UITableView) -> IndexPath? {
    guard let index = rows.firstIndex(where: { $0.id == restoreMachineId }) else { return nil }
    return IndexPath(row: index, section: 0)
  }

  func numberOfSections(in tableView: UITableView) -> Int { 1 }

  func tableView(_ tableView: UITableView, numberOfRowsInSection section: Int) -> Int {
    rows.count
  }

  func tableView(_ tableView: UITableView, cellForRowAt indexPath: IndexPath) -> UITableViewCell {
    let cell = tableView.dequeueReusableCell(withIdentifier: "machine", for: indexPath)
    let row = rows[indexPath.row]
    var config = cell.defaultContentConfiguration()
    config.text = row.title
    config.secondaryText = "\(row.subtitle) · \(row.session)"
    config.image = UIImage(systemName: row.symbol)
    config.imageProperties.preferredSymbolConfiguration = UIImage.SymbolConfiguration(
      textStyle: .body)
    config.directionalLayoutMargins = NSDirectionalEdgeInsets(
      top: 6, leading: 12, bottom: 6, trailing: 12)
    let disclosure = StockTVChrome.disclosureAccessory()
    cell.accessoryView = disclosure
    cell.accessoryType = .none
    cell.backgroundColor = .clear
    cell.contentView.backgroundColor = .clear
    cell.clipsToBounds = true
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
      cell.backgroundColor = .clear
    }
    return cell
  }

  func tableView(_ tableView: UITableView, didSelectRowAt indexPath: IndexPath) {
    lastMachineId = rows[indexPath.row].id
    restoreMachineId = lastMachineId
    pendingRestore = true
    tableView.accessibilityValue = restoreMachineId
    navigationController?.pushViewController(
      SelectionDetailController(machine: rows[indexPath.row]), animated: true)
  }
}
