package exact.android

object WearCatalogOwnershipTest {
    fun run() {
        val s = SceneState().apply { revision = 7 }
        val root = SceneNode(1).apply { width = 160f; height = 200f; contentHeight = 260f; flags = FLAG_SCROLLS; children = intArrayOf(2,4) }
        val list = SceneNode(2).apply {
            parentId = 1; generation = 3; role = ROLE_LIST; width = 160f; height = 130f
            children = intArrayOf(3)
        }
        val row = SceneNode(3).apply {
            parentId = 2; generation = 5; kind = KIND_BUTTON; role = ROLE_BUTTON
            width = 160f; height = 50f; flags = FLAG_PRESSABLE
        }
        val other = SceneNode(4).apply {
            parentId = 1; generation = 5; kind = KIND_BUTTON; role = ROLE_BUTTON
            width = 160f; height = 50f; y = 140f; flags = FLAG_PRESSABLE
        }
        for (n in listOf(root,list,row,other)) s.nodes[n.id] = n
        s.roots = intArrayOf(1)
        val own = s.wearCatalogOwnership
        check(!own.attach(2,3,6) { error("stale mount") })
        check(!own.attach(2,9,7) { error("wrong generation") })
        check(!own.attach(2,3,7) { null })
        check(!own.owns(2) && !own.owns(3))
        val before = hitTestScene(s,0,{null},20f,20f)
        check(before.pressableId == 3 && before.scrollId == 1)
        var detached = 0
        check(own.attach(2,3,7) { { detached++ } })
        check(!own.attach(2,3,7) { error("duplicate owner") })
        check(own.owns(2) && own.owns(3) && !own.owns(1) && !own.owns(4))
        val hit = hitTestScene(s,0,{null},20f,20f)
        check(hit.nativeCatalogOwned && hit.pressableId == 0 && hit.scrollId == 0)
        val scroll = hitTestScene(s,0,{null},20f,20f,nativeCatalogScrollHandoff=true)
        check(scroll.nativeCatalogOwned && scroll.scrollId == 1 && scroll.pressableId == 0 && scroll.gestureChain().isEmpty())
        check(hitTestScene(s,0,{null},20f,150f).pressableId == 4)
        check(CanvasAccessibility.hitVirtualAt(s,20f,20f,160f,200f) ==
            android.view.accessibility.AccessibilityNodeProvider.HOST_VIEW_ID)
        check(CanvasAccessibility.hitVirtualAt(s,20f,20f,160f,200f,nativeViewsEnabled=true) ==
            android.view.accessibility.AccessibilityNodeProvider.HOST_VIEW_ID)
        check(CanvasAccessibility.hitVirtualAt(s,20f,150f,160f,200f) == 4)
        s.revision++
        check(!own.owns(3))
        check(own.refresh(2,3,8) { true })
        check(own.owns(3) && detached == 0)
        check(!own.refresh(2,3,7) { error("stale refresh") })
        own.detach()
        own.detach()
        check(detached == 1 && !own.owns(3))
        check(hitTestScene(s,0,{null},20f,20f).pressableId == 3)
        check(s.revision == 8L)
        check(own.attach(2,3,8) { { detached++ } })
        s.resetOnDecodeFailure()
        check(detached == 2 && !own.owns(3))
        println("wear native ownership: one hit/AX owner, sibling retained; stale/failed/duplicate lease and reset retirement PASS")
    }
}
