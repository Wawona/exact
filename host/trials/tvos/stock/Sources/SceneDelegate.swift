import UIKit

final class SceneDelegate: UIResponder, UIWindowSceneDelegate {
  var window: UIWindow?

  func scene(
    _ scene: UIScene,
    willConnectTo session: UISceneSession,
    options connectionOptions: UIScene.ConnectionOptions
  ) {
    guard let windowScene = scene as? UIWindowScene else { return }
    if ProcessInfo.processInfo.arguments.contains("-StockUITest") {
      StockMachineCatalog.shared.resetFixture()
    }
    let window = UIWindow(windowScene: windowScene)
    let root = StockRootTabController()
    window.rootViewController = root
    self.window = window
    window.makeKeyAndVisible()

    // Supplemental in-process dump after first focus settle. Prove path uses
    // XCUI remote + XCUI tree as the independent AX record.
    DispatchQueue.main.asyncAfter(deadline: .now() + 1.2) { [weak window] in
      guard let window else { return }
      guard let docs = FileManager.default.urls(for: .documentDirectory, in: .userDomainMask).first
      else { return }
      AXFocusDump.write(
        from: window, to: docs.appendingPathComponent("ax-focus-launch.json"), tab: "launch")
    }
  }
}
