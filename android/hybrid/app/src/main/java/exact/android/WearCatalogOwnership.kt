package exact.android

/**
 * One UI-thread-owned native catalog lease. A renderer must finish attaching
 * its actual platform View before the corresponding Canvas subtree retires.
 * Scene revisions are strict ownership epochs; the host refreshes an admitted
 * stable subtree synchronously before the next UI frame or retires it. No product IDs or state.
 */
internal class WearCatalogOwnership(private val scene: SceneState) {
    private data class Lease(
        val revision: Long, val root: Int, val generation: Int,
        val members: Map<Int, Int>, val detach: () -> Unit,
    )
    private var lease: Lease? = null

    fun owns(id: Int): Boolean {
        val l = lease ?: return false
        return l.revision == scene.revision &&
            l.members[id]?.let { scene.nodes[id]?.generation == it } == true
    }

    private fun admittedMembers(root: Int, generation: Int, revision: Long): Map<Int, Int>? {
        if (scene.revision != revision) return null
        val list = scene.nodes[root] ?: return null
        if (list.generation != generation || list.role != ROLE_LIST || !visible(list)) return null
        var cursor = list
        val ancestry = HashSet<Int>()
        while (true) {
            if (!ancestry.add(cursor.id) || !visible(cursor) || cursor.isAxHidden ||
                cursor.isPressable || cursor.hasGesture || cursor.isDialogRoot) return null
            if (cursor.parentId == 0) {
                if (cursor.id !in scene.roots) return null
                break
            }
            val p = scene.nodes[cursor.parentId] ?: return null
            if (cursor.id !in p.children) return null
            cursor = p
        }
        val members = LinkedHashMap<Int, Int>()
        fun visit(node: SceneNode, depth: Int): Boolean {
            if (depth > 64 || members.put(node.id, node.generation) != null) return false
            if (node.kind == KIND_NATIVE_VIEW || node.kind == KIND_VIDEO || node.isEditable ||
                node.hasGesture || node.isReorderHandle || (node.id != root && node.isScrollable)) return false
            for (id in node.children) {
                val child = scene.nodes[id] ?: return false
                if (child.parentId != node.id || !visit(child, depth + 1)) return false
            }
            return true
        }
        if (!visit(list, 0)) return null
        return members
    }

    fun attach(root: Int, generation: Int, revision: Long, mount: () -> (() -> Unit)?): Boolean {
        if (lease != null) return false
        val members = admittedMembers(root, generation, revision) ?: return false
        val detach = mount() ?: return false
        // If a synchronous native attach caused a new scene, do not take it over.
        if (scene.revision != revision || scene.nodes[root]?.generation != generation ||
            members.any { (id, gen) -> scene.nodes[id]?.generation != gen }) {
            detach()
            return false
        }
        lease = Lease(revision, root, generation, members, detach)
        invalidatePaintAndAccessibility()
        return true
    }

    /** Rebind same live list and native view transactionally on the UI thread. */
    fun refresh(root: Int, generation: Int, revision: Long, update: () -> Boolean): Boolean {
        val old = lease ?: return false
        if (old.root != root || old.generation != generation) return false
        val members = admittedMembers(root, generation, revision) ?: return false
        if (!update()) return false
        if (scene.revision != revision || members.any { (id, gen) -> scene.nodes[id]?.generation != gen }) return false
        lease = Lease(revision, root, generation, members, old.detach)
        if (old.members != members || old.revision != revision) invalidatePaintAndAccessibility()
        return true
    }

    fun detach() {
        val old = lease ?: return
        // The real native owner must retire first. If retirement throws, do
        // not silently restore a second paint/AX owner.
        old.detach()
        lease = null
        invalidatePaintAndAccessibility()
    }

    private fun invalidatePaintAndAccessibility() {
        // RenderNodes can cache a parent with the old child paint.
        scene.nodes.values.forEach { it.renderDirty = true }
        scene.axTopologyChanged = true
        scene.axDeltaSeq++
    }

    private fun visible(node: SceneNode) =
        !node.inert && !node.isCovered && node.opacity > 0f && node.width > 0f && node.height > 0f
}
