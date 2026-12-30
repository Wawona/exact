import UIKit

final class SceneDelegate: UIResponder, UIWindowSceneDelegate {
  var window: UIWindow?

  func scene(
    _ scene: UIScene,
    willConnectTo session: UISceneSession,
    options connectionOptions: UIScene.ConnectionOptions
  ) {
    guard let windowScene = scene as? UIWindowScene else { return }
    let window = UIWindow(windowScene: windowScene)
    let root = StockRootTabController()
    // Launch args: -StockTab machines|settings|search|selection
    var wantSelection = false
    if let idx = ProcessInfo.processInfo.arguments.firstIndex(of: "-StockTab"),
      ProcessInfo.processInfo.arguments.count > idx + 1
    {
      switch ProcessInfo.processInfo.arguments[idx + 1] {
      case "settings": root.selectedIndex = 1
      case "search": root.selectedIndex = 2
      case "selection":
        root.selectedIndex = 0
        wantSelection = true
      default: root.selectedIndex = 0
      }
    }
    window.rootViewController = root
    self.window = window
    window.makeKeyAndVisible()

    if wantSelection {
      DispatchQueue.main.asyncAfter(deadline: .now() + 0.6) {
        guard let nav = root.viewControllers?.first as? UINavigationController,
          let machines = nav.viewControllers.first as? MachinesListController
        else { return }
        machines.tableView(
          machines.tableView, didSelectRowAt: IndexPath(row: 0, section: 0))
      }
    }

    // Defer AX dump until focus settles on the TV focus engine.
    DispatchQueue.main.asyncAfter(deadline: .now() + 1.5) { [weak window, weak root] in
      guard let window, let root else { return }
      guard let docs = FileManager.default.urls(for: .documentDirectory, in: .userDomainMask).first
      else { return }
      let tab: String
      if wantSelection {
        tab = "selection"
      } else {
        switch root.selectedIndex {
        case 1: tab = "settings"
        case 2: tab = "search"
        default: tab = "machines"
        }
      }
      AXFocusDump.write(
        from: window, to: docs.appendingPathComponent("ax-focus-\(tab).json"), tab: tab)
    }
  }
}
