import UIKit

#if os(iOS) && IMAGES && ACCESSIBILITY
// A section is already inset and scrolled by its scene. UIKit owns its
// cells, their content, the highlight and the interaction inside that box.
@MainActor final class ListRows: NSObject, UICollectionViewDataSource, UICollectionViewDelegate {
  struct Item {
    let id: UInt32
    let generation: UInt32
    let title: String
    let subtitle: String?
    let symbol: String
    let tint: UIColor
    let marker: UIColor?
    let disclosure: Bool
    let selected: Bool
    let height: CGFloat
    let source: UIControl
  }

  private final class Cell: UICollectionViewListCell {
    var rowHeight: CGFloat = 0
    override func preferredLayoutAttributesFitting(
      _ attributes: UICollectionViewLayoutAttributes
    ) -> UICollectionViewLayoutAttributes {
      let fitted = super.preferredLayoutAttributesFitting(attributes)
      fitted.size.height = rowHeight
      return fitted
    }

    override func prepareForReuse() {
      super.prepareForReuse()
      accessories = []
      accessibilityIdentifier = nil
      accessibilityLabel = nil
      accessibilityHint = nil
      accessibilityValue = nil
      contentConfiguration = nil
    }
  }

  let collection: UICollectionView
  let sidebar: Bool
  private var items: [Item] = []
  var activate: ((Item) -> Void)?

  init(sidebar: Bool) {
    self.sidebar = sidebar
    var config = UICollectionLayoutListConfiguration(appearance: sidebar ? .sidebar : .insetGrouped)
    config.showsSeparators = !sidebar
    config.backgroundColor = .clear
    let layout = UICollectionViewCompositionalLayout { _, environment in
      let section = NSCollectionLayoutSection.list(using: config, layoutEnvironment: environment)
      section.contentInsets = .zero
      return section
    }
    collection = UICollectionView(frame: .zero, collectionViewLayout: layout)
    super.init()
    collection.register(Cell.self, forCellWithReuseIdentifier: "row")
    collection.backgroundColor = .clear
    collection.isScrollEnabled = false
    collection.contentInsetAdjustmentBehavior = .never
    collection.autoresizingMask = [.flexibleWidth, .flexibleHeight]
    collection.dataSource = self
    collection.delegate = self
  }

  func detach() {
    for item in items where item.source.superview === collection.superview {
      item.source.isHidden = false
    }
    items = []
    collection.removeFromSuperview()
  }

  func update(_ next: [Item], in card: UIView) {
    if collection.superview !== card {
      detach()
      card.addSubview(collection)
    }
    for old in items where old.source.superview === card &&
      !next.contains(where: { $0.source === old.source }) {
      old.source.isHidden = false
    }
    items = next
    collection.frame = card.bounds
    for item in items { item.source.isHidden = true }
    collection.reloadData()
    collection.collectionViewLayout.invalidateLayout()
    collection.selectItem(at: items.firstIndex(where: { $0.selected }).map {
      IndexPath(item: $0, section: 0)
    }, animated: false, scrollPosition: [])
  }

  func collectionView(_ view: UICollectionView, numberOfItemsInSection section: Int) -> Int {
    items.count
  }

  func collectionView(_ view: UICollectionView, cellForItemAt path: IndexPath) -> UICollectionViewCell {
    let cell = view.dequeueReusableCell(withReuseIdentifier: "row", for: path) as! Cell
    let row = items[path.item]
    cell.rowHeight = row.height
    var content: UIListContentConfiguration
    if sidebar {
      content = row.subtitle == nil ? .sidebarCell() : .sidebarSubtitleCell()
    } else {
      content = row.subtitle == nil ? .cell() : .subtitleCell()
    }
    content.text = row.title
    content.secondaryText = row.subtitle
    content.textProperties.numberOfLines = 1
    content.secondaryTextProperties.numberOfLines = 1
    if row.subtitle != nil {
      // A scene fixes the row height. Preserve the system horizontal inset,
      // but leave room for both scaled lines before applying vertical margins.
      let lines = ceil(content.textProperties.font.lineHeight)
        + ceil(content.secondaryTextProperties.font.lineHeight)
        + content.textToSecondaryTextVerticalPadding
      let inset = max(0, floor((row.height - lines) / 2))
      content.axesPreservingSuperviewLayoutMargins = .horizontal
      content.directionalLayoutMargins.top = min(content.directionalLayoutMargins.top, inset)
      content.directionalLayoutMargins.bottom = min(content.directionalLayoutMargins.bottom, inset)
    }
    content.image = UIImage(systemName: row.symbol)
    content.imageProperties.tintColor = row.tint
    content.imageProperties.reservedLayoutSize = .init(width: 24, height: 0)
    cell.contentConfiguration = content
    cell.accessories = []
    if let tint = row.marker {
      let marker = UIImageView(image: UIImage(systemName: "circle.fill",
        withConfiguration: UIImage.SymbolConfiguration(pointSize: 9)))
      marker.tintColor = tint
      marker.isAccessibilityElement = false
      cell.accessories = [.customView(configuration: .init(customView: marker, placement: .trailing()))]
    } else if row.disclosure && !sidebar {
      cell.accessories = [.disclosureIndicator()]
    }
    cell.isAccessibilityElement = true
    cell.accessibilityIdentifier = row.source.accessibilityIdentifier
    cell.accessibilityLabel = row.source.accessibilityLabel ?? row.title
    cell.accessibilityValue = row.source.accessibilityValue
    cell.accessibilityHint = row.source.accessibilityHint
    cell.accessibilityTraits = row.source.accessibilityTraits.union(.button)
    if row.selected { cell.accessibilityTraits.insert(.selected) }
    return cell
  }

  func collectionView(_ view: UICollectionView, shouldHighlightItemAt path: IndexPath) -> Bool {
    items.indices.contains(path.item) && items[path.item].source.isEnabled
  }

  func collectionView(_ view: UICollectionView, didSelectItemAt path: IndexPath) {
    guard items.indices.contains(path.item) else { return }
    let row = items[path.item]
    if !row.selected { view.deselectItem(at: path, animated: false) }
    if row.source.isEnabled { activate?(row) }
  }
}
#endif
