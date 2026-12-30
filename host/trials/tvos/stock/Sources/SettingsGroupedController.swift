import UIKit

/// Stock Settings-style grouped form: switches and disclosure rows.
final class SettingsGroupedController: UITableViewController {
  private enum Section: Int, CaseIterable {
    case display
    case input
    case about
  }

  private var showVirtualCursor = false
  private var reduceMotion = false
  private let defaults = UserDefaults.standard

  init() {
    // tvOS: .grouped is the stock style (.insetGrouped is iOS-only).
    super.init(style: .grouped)
  }

  override func loadView() {
    let table = StockTVChrome.FocusTableView(frame: .zero, style: .grouped)
    tableView = table
    view = table
  }

  @available(*, unavailable)
  required init?(coder: NSCoder) {
    fatalError("init(coder:) has not been implemented")
  }

  override func viewDidLoad() {
    super.viewDidLoad()
    title = "Settings"
    showVirtualCursor = defaults.bool(forKey: "stock.settings.cursor")
    reduceMotion = defaults.bool(forKey: "stock.settings.motion")
    StockTVChrome.tightenTable(tableView)
    tableView.register(UITableViewCell.self, forCellReuseIdentifier: "settings")
    tableView.accessibilityIdentifier = "settings.list"
    tableView.isAccessibilityElement = false
  }

  override func viewWillAppear(_ animated: Bool) {
    super.viewWillAppear(animated)
    navigationController?.setNavigationBarHidden(false, animated: animated)
    navigationItem.title = nil
    navigationItem.titleView = StockTVChrome.compactTitleView("Settings")
    StockTVChrome.applyNavChrome(navigationController)
  }

  override func numberOfSections(in tableView: UITableView) -> Int {
    Section.allCases.count
  }

  override func tableView(_ tableView: UITableView, numberOfRowsInSection section: Int) -> Int {
    switch Section(rawValue: section)! {
    case .display: return 2
    case .input: return 1
    case .about: return 1
    }
  }

  override func tableView(_ tableView: UITableView, viewForHeaderInSection section: Int) -> UIView? {
    let title: String
    switch Section(rawValue: section)! {
    case .display: title = "Display"
    case .input: title = "Input"
    case .about: title = "About"
    }
    return StockTVChrome.sectionHeader(title: title, width: tableView.bounds.width)
  }

  override func tableView(_ tableView: UITableView, heightForHeaderInSection section: Int) -> CGFloat {
    36
  }

  override func tableView(_ tableView: UITableView, cellForRowAt indexPath: IndexPath) -> UITableViewCell {
    let cell = tableView.dequeueReusableCell(withIdentifier: "settings", for: indexPath)
    var config = cell.defaultContentConfiguration()
    cell.accessoryType = .none
    cell.accessoryView = nil
    cell.selectionStyle = .default
    config.directionalLayoutMargins = NSDirectionalEdgeInsets(
      top: 10, leading: 16, bottom: 10, trailing: 16)

    var accessory: UIImageView?

    switch Section(rawValue: indexPath.section)! {
    case .display:
      // TV HIG: focusable rows toggle state (not UISwitch).
      if indexPath.row == 0 {
        let state = showVirtualCursor ? "On" : "Off"
        config.text = "Show Virtual Cursor"
        config.secondaryText = state
        if showVirtualCursor {
          accessory = StockTVChrome.checkmarkAccessory()
          cell.accessoryView = accessory
        }
        cell.isAccessibilityElement = true
        cell.accessibilityIdentifier = "settings.cursor"
        cell.accessibilityLabel = "Show Virtual Cursor, \(state)"
        cell.accessibilityTraits = .button
      } else {
        let state = reduceMotion ? "On" : "Off"
        config.text = "Reduce Motion"
        config.secondaryText = state
        if reduceMotion {
          accessory = StockTVChrome.checkmarkAccessory()
          cell.accessoryView = accessory
        }
        cell.isAccessibilityElement = true
        cell.accessibilityIdentifier = "settings.motion"
        cell.accessibilityLabel = "Reduce Motion, \(state)"
        cell.accessibilityTraits = .button
      }
    case .input:
      config.text = "Remote mapping"
      config.secondaryText = "Siri Remote · Game Controller"
      accessory = StockTVChrome.disclosureAccessory()
      cell.accessoryView = accessory
      cell.isAccessibilityElement = true
      cell.accessibilityIdentifier = "settings.remote"
      cell.accessibilityLabel = "Remote mapping, Siri Remote, Game Controller"
      cell.accessibilityTraits = .button
    case .about:
      config.text = "tvOS stock lab"
      config.secondaryText = "CAROL-003 reference"
      cell.selectionStyle = .none
      cell.isAccessibilityElement = true
      cell.accessibilityIdentifier = "settings.about"
      cell.accessibilityLabel = "tvOS stock lab, CAROL-003 reference"
    }

    StockTVChrome.applyFocusColors(to: &config, focused: false, accessory: accessory)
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
    tableView.deselectRow(at: indexPath, animated: true)
    switch Section(rawValue: indexPath.section)! {
    case .display:
      if indexPath.row == 0 {
        showVirtualCursor.toggle()
        defaults.set(showVirtualCursor, forKey: "stock.settings.cursor")
      } else {
        reduceMotion.toggle()
        defaults.set(reduceMotion, forKey: "stock.settings.motion")
      }
      tableView.reloadRows(at: [indexPath], with: .none)
    case .input:
      let detail = SelectionDetailController(
        titleText: "Remote mapping",
        detail: "Stock focus + UIPress. Menu exits to system Home."
      )
      navigationController?.pushViewController(detail, animated: true)
    case .about:
      break
    }
  }
}
