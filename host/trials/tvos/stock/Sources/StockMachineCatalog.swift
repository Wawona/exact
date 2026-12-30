import Foundation

/// Disposable stock-lab fixture. Canonical four identities match the frozen
/// product seed. Add / Edit / Sort / Pin mutate this catalog only.
struct StockMachine: Equatable {
  let id: String
  var title: String
  let subtitle: String
  let summary: String
  let symbol: String
  let status: String
  let tag: String
  let session: String
  var pinned: Bool
}

final class StockMachineCatalog {
  static let shared = StockMachineCatalog()

  enum SortMode: String {
    case pinned
    case name
  }

  private let defaults = UserDefaults.standard
  private(set) var rows: [StockMachine] = []
  private(set) var sortMode: SortMode = .pinned

  private init() {
    reload()
  }

  func resetFixture() {
    defaults.removeObject(forKey: "stock.machines.sort")
    defaults.removeObject(forKey: "stock.machines.pinned")
    defaults.removeObject(forKey: "stock.machines.added")
    defaults.removeObject(forKey: "stock.machines.names")
    reload()
  }

  func reload() {
    sortMode = SortMode(rawValue: defaults.string(forKey: "stock.machines.sort") ?? "") ?? .pinned
    let pinned = Set(defaults.stringArray(forKey: "stock.machines.pinned") ?? ["apple-container"])
    let names = defaults.dictionary(forKey: "stock.machines.names") as? [String: String] ?? [:]
    var next = Self.seed
    if defaults.bool(forKey: "stock.machines.added") {
      next.append(Self.guest)
    }
    for i in next.indices {
      next[i].pinned = pinned.contains(next[i].id)
      if let renamed = names[next[i].id], !renamed.isEmpty {
        next[i].title = renamed
      }
    }
    rows = next
    applySort()
  }

  func setSort(_ mode: SortMode) {
    sortMode = mode
    defaults.set(mode.rawValue, forKey: "stock.machines.sort")
    applySort()
  }

  func togglePin(id: String) {
    guard let index = rows.firstIndex(where: { $0.id == id }) else { return }
    rows[index].pinned.toggle()
    persistPins()
    applySort()
  }

  func addGuest() {
    defaults.set(true, forKey: "stock.machines.added")
    reload()
  }

  func markEdited(id: String) {
    guard let row = rows.first(where: { $0.id == id }) else { return }
    var names = defaults.dictionary(forKey: "stock.machines.names") as? [String: String] ?? [:]
    let edited = row.title.hasSuffix(" edited") ? row.title : "\(row.title) edited"
    names[id] = edited
    defaults.set(names, forKey: "stock.machines.names")
    reload()
  }

  func machine(id: String) -> StockMachine? {
    rows.first { $0.id == id }
  }

  func machine(title: String) -> StockMachine? {
    rows.first { $0.title == title || $0.title == "\(title) edited" }
  }

  private func persistPins() {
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
    ["apple-container", "desk", "laptop", "lab", "guest-box"].firstIndex(of: id) ?? 99
  }

  private static let seed: [StockMachine] = [
    StockMachine(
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
    StockMachine(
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
    StockMachine(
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
    StockMachine(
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

  private static let guest = StockMachine(
    id: "guest-box",
    title: "Guest box",
    subtitle: "fixture · bridge",
    summary: "Disposable stock-lab fixture. Not a Wawona product machine.",
    symbol: "plus.rectangle.on.rectangle",
    status: "Fixture",
    tag: "guest",
    session: "Idle",
    pinned: false
  )
}
