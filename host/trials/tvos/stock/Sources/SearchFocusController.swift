import UIKit

/// Stock TV Search via `UISearchContainerViewController` (navigationItem.searchController is iOS-only).
final class SearchResultsController: UITableViewController {
  /// Same four catalog names as Machines (frozen product seed).
  private let allItems = [
    "Apple Container",
    "Desktop Linux",
    "Travel laptop",
    "Lab box",
  ]
  private var filtered: [String] = []
  var onSelect: ((String) -> Void)?

  init() {
    super.init(style: .plain)
    filtered = allItems
  }

  @available(*, unavailable)
  required init?(coder: NSCoder) {
    fatalError("init(coder:) has not been implemented")
  }

  override func viewDidLoad() {
    super.viewDidLoad()
    tableView.register(UITableViewCell.self, forCellReuseIdentifier: "hit")
  }

  func applyQuery(_ query: String) {
    let trimmed = query.trimmingCharacters(in: .whitespacesAndNewlines)
    if trimmed.isEmpty {
      filtered = allItems
    } else {
      filtered = allItems.filter { $0.localizedCaseInsensitiveContains(trimmed) }
    }
    tableView.reloadData()
  }

  override func tableView(_ tableView: UITableView, numberOfRowsInSection section: Int) -> Int {
    filtered.count
  }

  override func tableView(_ tableView: UITableView, cellForRowAt indexPath: IndexPath)
    -> UITableViewCell
  {
    let cell = tableView.dequeueReusableCell(withIdentifier: "hit", for: indexPath)
    var config = cell.defaultContentConfiguration()
    config.text = filtered[indexPath.row]
    config.textProperties.font = .preferredFont(forTextStyle: .body)
    config.directionalLayoutMargins = NSDirectionalEdgeInsets(
      top: 10, leading: 16, bottom: 10, trailing: 16)
    cell.contentConfiguration = config
    cell.configurationUpdateHandler = { cell, state in
      guard var next = cell.contentConfiguration as? UIListContentConfiguration else { return }
      next.textProperties.font = .preferredFont(forTextStyle: .body)
      next.textProperties.color = state.isFocused ? .black : .white
      cell.contentConfiguration = next
    }
    cell.accessibilityIdentifier = "search.hit.\(indexPath.row)"
    return cell
  }

  override func tableView(_ tableView: UITableView, didSelectRowAt indexPath: IndexPath) {
    onSelect?(filtered[indexPath.row])
  }
}

final class SearchFocusController: UIViewController, UISearchResultsUpdating {
  private let results = SearchResultsController()
  private var container: UISearchContainerViewController!

  override func viewDidLoad() {
    super.viewDidLoad()
    title = "Search"
    navigationItem.titleView = StockTVChrome.compactTitleView("Search")
    StockTVChrome.applyNavChrome(navigationController)
    view.backgroundColor = .black

    let search = UISearchController(searchResultsController: results)
    search.searchResultsUpdater = self
    search.obscuresBackgroundDuringPresentation = false
    search.searchBar.placeholder = "Machines"

    container = UISearchContainerViewController(searchController: search)
    addChild(container)
    container.view.translatesAutoresizingMaskIntoConstraints = false
    view.addSubview(container.view)
    NSLayoutConstraint.activate([
      container.view.leadingAnchor.constraint(equalTo: view.leadingAnchor),
      container.view.trailingAnchor.constraint(equalTo: view.trailingAnchor),
      container.view.topAnchor.constraint(equalTo: view.topAnchor),
      container.view.bottomAnchor.constraint(equalTo: view.bottomAnchor),
    ])
    container.didMove(toParent: self)

    results.onSelect = { [weak self] name in
      self?.navigationController?.pushViewController(
        SelectionDetailController(titleText: name, detail: "Search selection · stock catalog"),
        animated: true
      )
    }
  }

  func updateSearchResults(for searchController: UISearchController) {
    results.applyQuery(searchController.searchBar.text ?? "")
  }
}
