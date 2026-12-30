import UIKit

/// Stock TV chrome: tab bar with Machines, Settings, Search.
/// Matches HIG remote-first focus, not Exact Contract product routing.
final class StockRootTabController: UITabBarController {
  override func viewDidLoad() {
    super.viewDidLoad()
    view.backgroundColor = .black

    let machines = UINavigationController(rootViewController: MachinesListController())
    machines.tabBarItem = UITabBarItem(title: "Machines", image: UIImage(systemName: "desktopcomputer"), tag: 0)

    let settings = UINavigationController(rootViewController: SettingsGroupedController())
    settings.tabBarItem = UITabBarItem(title: "Settings", image: UIImage(systemName: "gearshape"), tag: 1)

    let search = UINavigationController(rootViewController: SearchFocusController())
    search.tabBarItem = UITabBarItem(title: "Search", image: UIImage(systemName: "magnifyingglass"), tag: 2)

    viewControllers = [machines, settings, search]
  }

  override var preferredFocusEnvironments: [any UIFocusEnvironment] {
    if let selected = selectedViewController {
      return [selected]
    }
    return super.preferredFocusEnvironments
  }
}
