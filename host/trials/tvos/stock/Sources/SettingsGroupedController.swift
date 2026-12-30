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
    title = "Settings"
    tableView.register(UITableViewCell.self, forCellReuseIdentifier: "settings")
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

  override func tableView(_ tableView: UITableView, titleForHeaderInSection section: Int) -> String? {
    switch Section(rawValue: section)! {
    case .display: return "Display"
    case .input: return "Input"
    case .about: return "About"
    }
  }

  override func tableView(_ tableView: UITableView, cellForRowAt indexPath: IndexPath) -> UITableViewCell {
    let cell = tableView.dequeueReusableCell(withIdentifier: "settings", for: indexPath)
    var config = cell.defaultContentConfiguration()
    cell.accessoryType = .none
    cell.selectionStyle = .default

    switch Section(rawValue: indexPath.section)! {
    case .display:
      // TV HIG: focusable rows toggle state (not UISwitch).
      if indexPath.row == 0 {
        let state = showVirtualCursor ? "On" : "Off"
        config.text = "Show Virtual Cursor"
        config.secondaryText = state
        cell.accessoryType = showVirtualCursor ? .checkmark : .none
        cell.accessibilityIdentifier = "settings.cursor"
        cell.accessibilityLabel = "Show Virtual Cursor, \(state)"
      } else {
        let state = reduceMotion ? "On" : "Off"
        config.text = "Reduce Motion"
        config.secondaryText = state
        cell.accessoryType = reduceMotion ? .checkmark : .none
        cell.accessibilityIdentifier = "settings.motion"
        cell.accessibilityLabel = "Reduce Motion, \(state)"
      }
    case .input:
      config.text = "Remote mapping"
      config.secondaryText = "Siri Remote · Game Controller"
      cell.accessoryType = .disclosureIndicator
      cell.accessibilityIdentifier = "settings.remote"
      cell.accessibilityLabel = "Remote mapping, Siri Remote, Game Controller"
    case .about:
      config.text = "tvOS stock lab"
      config.secondaryText = "CAROL-003 reference"
      cell.selectionStyle = .none
      cell.accessibilityIdentifier = "settings.about"
      cell.accessibilityLabel = "tvOS stock lab, CAROL-003 reference"
    }

    config.textProperties.font = .preferredFont(forTextStyle: .headline)
    config.secondaryTextProperties.font = .preferredFont(forTextStyle: .subheadline)
    // Focus-safe colors via configurationUpdateHandler (not fixed .label).
    cell.contentConfiguration = config
    cell.configurationUpdateHandler = { cell, state in
      guard var next = cell.contentConfiguration as? UIListContentConfiguration else { return }
      next.textProperties.font = .preferredFont(forTextStyle: .headline)
      next.secondaryTextProperties.font = .preferredFont(forTextStyle: .subheadline)
      if state.isFocused {
        next.textProperties.color = .black
        next.secondaryTextProperties.color = UIColor(white: 0.25, alpha: 1)
      } else {
        next.textProperties.color = .white
        next.secondaryTextProperties.color = .lightGray
      }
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
      } else {
        reduceMotion.toggle()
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
