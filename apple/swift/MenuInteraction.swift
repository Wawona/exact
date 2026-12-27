@MainActor func hasMenuInteraction(_ view: UIView) -> Bool {
  view.interactions.contains { interaction in
    if interaction is UIContextMenuInteraction { return true }
    if #available(iOS 16, *) { return interaction is UIEditMenuInteraction }
    // Before edit menus were separate interactions, UIKit text interaction
    // owned the selection gestures and the responder's editing menu.
    return interaction is UITextInteraction
  }
}
