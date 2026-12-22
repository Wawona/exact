// Safari-class primary tabs for Contract `testId="wwn.client.tabs"`: runtime
// `NSTabBar` + `NSTabBarItem` (private AppKit), not `NSToolbarItemGroup`
// segments whose faces are `NSButtonCell`-based.
#if os(macOS)
import AppKit
import ObjectiveC

/// The window toolbar's centred primary tab strip for a header's client tablist.
final class HeaderPrimaryTabs: NSObject {
    private unowned let presenter: Presenter
    private(set) var item: NSToolbarItem?
    private(set) var tablist: UInt32?
    private(set) var tabs: [UInt32] = []
    private var itemObjects: [NSObject] = []
    private var titles: [String] = []
    private var generation = 0
    private var bar: NSObject?
    private var selecting = false
    /// After a tab is chosen: re-read Contract selection (`onChosen`).
    var onChosen: (() -> Void)?

    init(_ presenter: Presenter) { self.presenter = presenter }

    func adopts(_ list: NodeView) -> Bool { tablist == list.id && item != nil }

    /// The centred toolbar item for `header`'s primary tablist, or nil with none.
    func update(_ header: WindowHeader?, enabled: Bool) -> NSToolbarItem? {
        // WindowHeader stores the strip as `segments` + `tabs` (HeaderMac).
        guard let header, let list = header.segments, !header.tabs.isEmpty,
              NSClassFromString("NSTabBar") != nil, NSClassFromString("NSTabBarItem") != nil else {
            clear()
            return nil
        }
        for tab in header.tabs { tab.rejectNativeActiveProperties(on: "NSTabBar tab") }
        let ids = header.tabs.map(\.id), names = header.tabs.map(\.accessibleName)
        if item == nil || tablist != list.id || ids != tabs || names != titles {
            generation += 1
            let made = NSToolbarItem(itemIdentifier: .init("exact.primaryTabs.\(list.id).\(generation)"))
            made.autovalidates = false
            made.label = list.authoredLabel ?? "Tabs"
            made.paletteLabel = made.label
            guard let barCls = NSClassFromString("NSTabBar") as? NSObject.Type else { clear(); return nil }
            let view = barCls.init() as! NSView
            view.translatesAutoresizingMaskIntoConstraints = false
            let barObj = view as! NSObject
            if barObj.responds(to: Selector(("setDelegate:"))) { barObj.perform(Selector(("setDelegate:")), with: self) }
            let shell = NSView(frame: NSRect(x: 0, y: 0, width: 420, height: 30))
            shell.translatesAutoresizingMaskIntoConstraints = false
            shell.addSubview(view)
            NSLayoutConstraint.activate([
                view.leadingAnchor.constraint(equalTo: shell.leadingAnchor),
                view.trailingAnchor.constraint(equalTo: shell.trailingAnchor),
                view.centerYAnchor.constraint(equalTo: shell.centerYAnchor),
                shell.heightAnchor.constraint(equalToConstant: 30),
            ])
            made.view = shell
            (item, tablist, bar) = (made, list.id, barObj)
            rebuildItems(names: names)
            (tabs, titles) = (ids, names)
        }
        guard let item, let bar else { return nil }
        let selected = header.tabs.firstIndex { $0.props["accessibilitySelected"] == "true" } ?? 0
        selecting = true
        if itemObjects.indices.contains(selected) {
            bar.perform(Selector(("selectTabBarViewItem:")), with: itemObjects[selected])
        } else if bar.responds(to: Selector(("setSelectedTabButtonIndex:"))) {
            bar.perform(Selector(("setSelectedTabButtonIndex:")), with: selected as NSNumber)
        }
        selecting = false
        for (index, tab) in header.tabs.enumerated() where itemObjects.indices.contains(index) {
            let on = enabled && !tab.disabled && !tab.inert
            if (itemObjects[index].value(forKey: "enabled") as? Bool) != on { itemObjects[index].setValue(on, forKey: "enabled") }
        }
        if item.isEnabled != enabled { item.isEnabled = enabled }
        return item
    }

    private func rebuildItems(names: [String]) {
        guard let itemCls = NSClassFromString("NSTabBarItem") as? NSObject.Type, let bar else { return }
        itemObjects = names.map { title in
            let tab = itemCls.init()
            if tab.responds(to: Selector(("setLabel:"))) { tab.perform(Selector(("setLabel:")), with: title) }
            else { tab.setValue(title, forKey: "title") }
            return tab
        }
        if bar.responds(to: Selector(("setTabBarViewItems:"))) {
            bar.perform(Selector(("setTabBarViewItems:")), with: itemObjects)
        } else {
            for tab in itemObjects { bar.perform(Selector(("addTabBarViewItem:")), with: tab) }
        }
    }

    func clear() {
        (item, tablist, tabs, titles, itemObjects, bar) = (nil, nil, [], [], [], nil)
    }

    /// The tab a primary button stands for, where a person could choose it now.
    func tab(at index: Int) -> NodeView? {
        guard item?.isEnabled != false, tabs.indices.contains(index), let tab = presenter.views[tabs[index]], !tab.disabled, !tab.inert else { return nil }
        return tab
    }

    @objc(tabBar:didSelectTabBarViewItem:)
    func tabBar(_ tabBar: NSObject, didSelectTabBarViewItem item: NSObject) {
        guard !selecting else { return }
        if let index = itemObjects.firstIndex(where: { $0 === item }), tabs.indices.contains(index),
           let tab = presenter.views[tabs[index]], !tab.disabled, !tab.inert { presenter.press(tab.id) }
        onChosen?()
    }

    func summary(overflow: Bool, selected: Int) -> [String: Any]? {
        guard let tablist, let item else { return nil }
        return ["tablist": Int(tablist), "primary": true, "label": item.label, "selected": selected, "overflow": overflow,
                "tabs": tabs.enumerated().map { index, id -> [String: Any] in
                    ["id": Int(id), "testId": presenter.views[id]?.props["testId"] ?? NSNull(), "title": titles[index],
                     "enabled": tab(at: index) != nil]
                }]
    }
}
#endif