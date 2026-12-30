#!/bin/bash
# From the Exact root, exercise the real layer-only methods without a simulator.
set -euo pipefail
work=$(mktemp -d)
trap 'rm -f "$work/main.swift" "$work/probe"; rmdir "$work"' EXIT
{
cat <<'SWIFT'
import QuartzCore

struct ExactSceneAuthored { let state: UInt32 }
enum SceneState { static let displayNone: UInt32 = 1 << 5 }
enum Table { case authored }
final class Snapshot {
  var parents = [UInt32: Int64]()
  var concealed = Set<UInt32>()
  func parent(_ id: UInt32) -> Int64 { parents[id] ?? -1 }
  func row(_ id: UInt32, _ table: Table) -> ExactSceneAuthored? {
    concealed.contains(id) ? ExactSceneAuthored(state: SceneState.displayNone) : nil
  }
}
final class RecyclePool { var layers = [CALayer]() }
final class Session {
  var recyclePool: AnyObject? = RecyclePool()
  var pool: RecyclePool { recyclePool as! RecyclePool }
  var layers = [UInt32: CALayer]()
  let views = [UInt32: CALayer]() // Always empty in this probe.
  var displayNoneHidden = Set<UInt32>()
  func resetPooledLayerMotion(_ host: Session, _ layer: CALayer) {}
  func cancelFoldPaintTree(_ host: Session, _ layer: CALayer) {}
  func resetPooledLayerScope(_ layer: CALayer) {}
  func canPoolLayer(_ layer: CALayer) -> Bool { true }
SWIFT
sed -n '/^  private func displayNone(/,/^  }$/p; /^  private func applyDisplayNone(/,/^  }$/p' apple/swift/ApplierApply.swift
sed -n '/^  func poolRemovedLayer(/,/^  func takePooledLayer()/p' apple/swift/RowRecycle.swift
cat <<'SWIFT'
  func run() {
    let tree = Snapshot()
    let paint = CALayer()
    layers[130] = paint
    for id in UInt32(1)...130 { tree.parents[id] = Int64(id - 1) }
    tree.concealed.insert(0)
    applyDisplayNone(130, tree)
    precondition(paint.isHidden && displayNoneHidden.contains(130))
    tree.concealed.removeAll()
    applyDisplayNone(130, tree)
    precondition(!paint.isHidden)
    tree.parents[0] = 129
    applyDisplayNone(130, tree)
    precondition(paint.isHidden)
    tree.parents[130] = -1
    applyDisplayNone(130, tree)
    precondition(!paint.isHidden)
    tree.parents[130] = 130
    applyDisplayNone(130, tree)
    precondition(paint.isHidden)
    poolRemovedLayer(layers.removeValue(forKey: 130)!)
    let next = takePooledLayer()
    precondition(next === paint && !paint.isHidden && paint.superlayer == nil)
    print("PASS depth=130, reveal, ancestor cycle, reparent, self-cycle, CALayer reuse")
  }
}
Session().run()
SWIFT
} > "$work/main.swift"
xcrun --sdk macosx swiftc -D APPEARANCE -module-cache-path "${TMPDIR:-/tmp}/exact-layer-cache" "$work/main.swift" -o "$work/probe"
"$work/probe"
