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
    // System focus plate draws the white card. A second white fill bled past it.
    titleLabelView.textColor = focused ? .black : .white
    backgroundColor = .clear
    contentView.backgroundColor = .clear
    clipsToBounds = true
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
    filtered = currentItems()
  }

  private func currentItems() -> [String] {
    var names = allItems
    for row in StockMachineCatalog.shared.rows where !names.contains(row.title) {
      names.append(row.title)
    }
    return names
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
    let items = currentItems()
    let trimmed = query.trimmingCharacters(in: .whitespacesAndNewlines)
    if trimmed.isEmpty {
      filtered = items
    } else {
      filtered = items.filter { $0.localizedCaseInsensitiveContains(trimmed) }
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
  private var resultsTop: NSLayoutConstraint?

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
    // Stock search keeps the linear keyboard under the field. Results start
    // below that band so they cannot cover the keys.
    let top = results.view.topAnchor.constraint(equalTo: view.topAnchor, constant: 390)
    resultsTop = top
    NSLayoutConstraint.activate([
      results.view.leadingAnchor.constraint(equalTo: view.leadingAnchor),
      results.view.trailingAnchor.constraint(equalTo: view.trailingAnchor),
      top,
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
      let detail: SelectionDetailController
      if let machine = StockMachineCatalog.shared.machine(title: name) {
        detail = SelectionDetailController(machine: machine)
      } else {
        detail = SelectionDetailController(titleText: name, detail: name)
      }
      self?.navigationController?.pushViewController(detail, animated: true)
    }
  }

  override func viewWillAppear(_ animated: Bool) {
    super.viewWillAppear(animated)
    // Tab bar already names Search. Drop the second title and the gap under it.
    navigationController?.setNavigationBarHidden(true, animated: animated)
    StockTVChrome.styleSearchBar(searchController.searchBar)
    results.applyQuery(searchController.searchBar.text ?? "")
  }

  override func viewDidAppear(_ animated: Bool) {
    super.viewDidAppear(animated)
    StockTVChrome.styleSearchBar(searchController.searchBar)
    // One check after the keyboard settles. Do not walk the window on layout.
    DispatchQueue.main.asyncAfter(deadline: .now() + 0.45) { [weak self] in
      self?.pinResultsAfterKeyboardSettles()
    }
  }

  private var keyboardWasVisible = false

  /// Keep the keyboard band while keys are showing. After Menu hides them,
  /// lift the filtered row up under the search field.
  private func pinResultsAfterKeyboardSettles() {
    guard isViewLoaded, view.window != nil else { return }
    let barFrame = searchController.searchBar.convert(searchController.searchBar.bounds, to: view)
    let next: CGFloat
    if keyboardKeysVisible() {
      keyboardWasVisible = true
      next = 390
    } else if keyboardWasVisible {
      next = barFrame.maxY + 16
    } else {
      next = 390
    }
    if abs((resultsTop?.constant ?? 0) - next) > 0.5 {
      resultsTop?.constant = next
    }
  }

  private func keyboardKeysVisible() -> Bool {
    guard let window = view.window else { return false }
    var found = false
    func walk(_ node: UIView) {
      if found { return }
      let frame = node.convert(node.bounds, to: view)
      let keyLike =
        frame.height >= 28 && frame.height <= 100 && frame.width >= 28 && frame.width <= 160
        && frame.minY > 180 && frame.minY < 420
      if keyLike, !node.isHidden, node.alpha > 0.05 {
        found = true
        return
      }
      node.subviews.forEach(walk)
    }
    walk(window)
    return found
  }

  override func viewDidLayoutSubviews() {
    super.viewDidLayoutSubviews()
    StockTVChrome.styleSearchBar(searchController.searchBar)
    // Keep results under the stock keyboard band. Walking the window on every
    // layout moved Search off screen during the remote prove.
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
