import UIKit

/// Result row with an owned label. UISearchController fades its results
/// controller while the keyboard is focused, which drops unfocused titles
/// to about 4:1. This cell paints its own white / black text.
final class SearchHitCell: UITableViewCell {
  let titleLabelView = UILabel()

  override init(style: UITableViewCell.CellStyle, reuseIdentifier: String?) {
    super.init(style: style, reuseIdentifier: reuseIdentifier)
    backgroundColor = .clear
    contentView.backgroundColor = .clear
    titleLabelView.translatesAutoresizingMaskIntoConstraints = false
    titleLabelView.font = .preferredFont(forTextStyle: .body)
    titleLabelView.textColor = .white
    titleLabelView.numberOfLines = 1
    contentView.addSubview(titleLabelView)
    NSLayoutConstraint.activate([
      titleLabelView.leadingAnchor.constraint(equalTo: contentView.leadingAnchor, constant: 24),
      titleLabelView.trailingAnchor.constraint(equalTo: contentView.trailingAnchor, constant: -24),
      titleLabelView.centerYAnchor.constraint(equalTo: contentView.centerYAnchor),
    ])
  }

  @available(*, unavailable)
  required init?(coder: NSCoder) {
    fatalError("init(coder:) has not been implemented")
  }

  func apply(name: String, focused: Bool) {
    titleLabelView.text = name
    titleLabelView.textColor = focused ? .black : .white
    backgroundColor = focused ? .white : .clear
    contentView.backgroundColor = focused ? .white : .clear
  }

  override func didUpdateFocus(
    in context: UIFocusUpdateContext, with coordinator: UIFocusAnimationCoordinator
  ) {
    super.didUpdateFocus(in: context, with: coordinator)
    let focused = context.nextFocusedView === self || isFocused
    coordinator.addCoordinatedAnimations {
      self.apply(name: self.titleLabelView.text ?? "", focused: focused)
    }
  }
}

/// Stock TV Search results. Owned by SearchFocusController, not by
/// `UISearchController.searchResultsController`, so the keyboard cannot dim them.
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

  override func loadView() {
    let table = StockTVChrome.FocusTableView(frame: .zero, style: .plain)
    tableView = table
    view = table
  }

  @available(*, unavailable)
  required init?(coder: NSCoder) {
    fatalError("init(coder:) has not been implemented")
  }

  override func viewDidLoad() {
    super.viewDidLoad()
    tableView.backgroundColor = .black
    tableView.register(SearchHitCell.self, forCellReuseIdentifier: "hit")
    tableView.accessibilityIdentifier = "search.results"
    tableView.isAccessibilityElement = false
    tableView.rowHeight = 66
    StockTVChrome.tightenTable(tableView)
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
    let cell = tableView.dequeueReusableCell(withIdentifier: "hit", for: indexPath) as! SearchHitCell
    let name = filtered[indexPath.row]
    cell.apply(name: name, focused: cell.isFocused)
    cell.isAccessibilityElement = true
    cell.accessibilityIdentifier = "search.hit.\(name.lowercased().replacingOccurrences(of: " ", with: "-"))"
    cell.accessibilityLabel = name
    cell.accessibilityTraits = .button
    return cell
  }

  override func tableView(_ tableView: UITableView, didSelectRowAt indexPath: IndexPath) {
    onSelect?(filtered[indexPath.row])
  }
}

final class SearchFocusController: UIViewController, UISearchResultsUpdating, UISearchBarDelegate {
  private let results = SearchResultsController()
  private var container: UISearchContainerViewController!
  private var searchController: UISearchController!
  private let placeholderOverlay = UILabel()

  override func viewDidLoad() {
    super.viewDidLoad()
    title = "Search"
    view.backgroundColor = .black

    // tvOS requires a results controller, then fades it while the keyboard
    // owns focus. Keep a blank controller in that slot and draw the real
    // results as a sibling so titles stay white.
    let fadedSlot = UIViewController()
    fadedSlot.view.backgroundColor = .clear
    fadedSlot.view.isUserInteractionEnabled = false
    let search = UISearchController(searchResultsController: fadedSlot)
    search.searchResultsUpdater = self
    search.obscuresBackgroundDuringPresentation = false
    // System tvOS placeholder stays near gray 76 (~2.45:1). Draw a readable
    // overlay and keep the field's AX label as Search machines.
    search.searchBar.placeholder = " "
    search.searchBar.delegate = self
    searchController = search
    StockTVChrome.styleSearchBar(search.searchBar)

    placeholderOverlay.translatesAutoresizingMaskIntoConstraints = false
    placeholderOverlay.text = "Machines"
    placeholderOverlay.font = .preferredFont(forTextStyle: .title3)
    placeholderOverlay.textColor = UIColor(white: 0.92, alpha: 1)
    placeholderOverlay.isAccessibilityElement = false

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

    addChild(results)
    results.view.translatesAutoresizingMaskIntoConstraints = false
    view.addSubview(results.view)
    NSLayoutConstraint.activate([
      results.view.leadingAnchor.constraint(equalTo: view.leadingAnchor),
      results.view.trailingAnchor.constraint(equalTo: view.trailingAnchor),
      // Below the stock search bar and linear keyboard.
      results.view.topAnchor.constraint(equalTo: view.topAnchor, constant: 390),
      results.view.bottomAnchor.constraint(equalTo: view.bottomAnchor),
    ])
    results.didMove(toParent: self)
    view.bringSubviewToFront(results.view)

    search.searchBar.addSubview(placeholderOverlay)
    NSLayoutConstraint.activate([
      placeholderOverlay.leadingAnchor.constraint(
        equalTo: search.searchBar.leadingAnchor, constant: 108),
      placeholderOverlay.centerYAnchor.constraint(equalTo: search.searchBar.centerYAnchor),
    ])

    results.onSelect = { [weak self] name in
      self?.navigationController?.pushViewController(
        SelectionDetailController(titleText: name, detail: "Search selection · \(name)"),
        animated: true
      )
    }
  }

  override func viewWillAppear(_ animated: Bool) {
    super.viewWillAppear(animated)
    navigationController?.setNavigationBarHidden(false, animated: animated)
    StockTVChrome.styleSearchBar(searchController.searchBar)
  }

  override func viewDidAppear(_ animated: Bool) {
    super.viewDidAppear(animated)
    StockTVChrome.styleSearchBar(searchController.searchBar)
  }

  override func viewDidLayoutSubviews() {
    super.viewDidLayoutSubviews()
    StockTVChrome.styleSearchBar(searchController.searchBar)
    view.bringSubviewToFront(results.view)
  }

  func updateSearchResults(for searchController: UISearchController) {
    let text = searchController.searchBar.text ?? ""
    placeholderOverlay.isHidden = !text.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
    results.applyQuery(text)
  }

  func searchBar(_ searchBar: UISearchBar, textDidChange searchText: String) {
    placeholderOverlay.isHidden = !searchText.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
    results.applyQuery(searchText)
  }

  /// Used by the remote prove path to type a filter without -StockTab shortcuts.
  func applyFilter(_ query: String) {
    searchController.searchBar.text = query
    results.applyQuery(query)
  }
}
