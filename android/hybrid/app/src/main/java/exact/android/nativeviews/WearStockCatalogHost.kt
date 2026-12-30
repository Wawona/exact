package exact.android

import android.app.Activity
import android.graphics.Rect
import android.util.Log
import android.view.MotionEvent
import android.widget.FrameLayout
import kotlin.math.abs
import kotlin.math.roundToInt

/** One live stock Wear list per root. Exact is the sole scene/geometry/action owner. */
internal class WearStockCatalogHost(
    activity: Activity,
    private val root: FrameLayout,
    private val scene: SceneState,
    private val canvas: ExactCanvasView,
    private val press: (Long, Int, Int) -> Unit,
) : AutoCloseable {
    private val activity = activity
    private val density = activity.resources.displayMetrics.density
    private var renderer: ExactWearStockRenderer? = null
    private var listIdentity: Pair<Int, Int>? = null
    private val factory: ExactWearStockRendererFactory? = if (activity.isWearDevice()) try {
        Class.forName("exact.wear.material3.ExactWearStockRendererFactoryImpl")
            .getDeclaredConstructor().newInstance() as ExactWearStockRendererFactory
    } catch (e: ReflectiveOperationException) {
        Log.w("ExactWearStock", "No admitted stock Wear factory", e); null
    } catch (e: ClassCastException) {
        Log.w("ExactWearStock", "Stock Wear factory type refused", e); null
    } catch (e: LinkageError) {
        Log.w("ExactWearStock", "Stock Wear factory linkage refused", e); null
    } else null

    private val callbacks = object : ExactWearStockCallbacks {
        override fun canPaintSymbol(symbol: WearCatalogProjection.Symbol) = canvas.wearCanPaintSymbol(symbol)
        override fun drawableForSymbol(symbol: WearCatalogProjection.Symbol) = canvas.wearSymbolDrawable(symbol)
        override fun press(target: WearCatalogProjection.Target) {
            if (scene.wearCatalogOwnership.owns(target.id)) WearCatalogProjection.dispatch(scene, target, this@WearStockCatalogHost.press)
        }
        override fun handoffTouch(event: MotionEvent): Boolean = canvas.dispatchNativeViewHandoffTouch(event)
        override fun rotary(event: MotionEvent): Boolean = canvas.dispatchWearCatalogRotary(event)
    }

    fun sync() {
        val supplier = factory ?: return
        if (canvas.width <= 0 || canvas.height <= 0) { retire(); return }
        if (scene.hasActiveModalEntry()) { retire(); return }
        val attempts = scene.nodes.values.filter { it.role == ROLE_LIST }.map { n ->
            n to WearCatalogProjection.project(scene,n.id)
        }
        val candidates = attempts.mapNotNull { (n,p) -> (p as? WearCatalogProjection.Result.Ready)?.value?.let { n to it } }
        if (candidates.size != 1) {
            refuse("expected one active list, got ${candidates.size}; " +
                attempts.mapNotNull { (_,p) -> (p as? WearCatalogProjection.Result.Refused)?.reason }.distinct().joinToString("; "))
            return
        }
        val (list, catalog) = candidates.single()
        val frames = ArrayList<WearStockFrame>()
        for (row in catalog.rows) {
            if (row.kind == WearCatalogProjection.Kind.Radio || !row.symbols.all(callbacks::canPaintSymbol)) {
                refuse("unsupported stock row kind or unresolved native symbol"); return
            }
            val node = scene.nodes[row.identity.first] ?: run { retire(); return }
            val geometry = projectStockRowGeometryCore(scene, node,
                hiddenReorderRowId = canvas.hiddenReorderRowId(),
                viewHeightDp = canvas.height / density, viewWidthDp = canvas.width / density,
                transformFor = canvas::gestureTransform,
            ) ?: continue // the admitted list contains only live rows; clipped rows have no native frame
            if (abs(geometry.rotationDeg) > 0.001 || abs(geometry.scale - 1f) > 0.001 ||
                geometry.localClipQuadDp != null || geometry.alpha < 0.999 || geometry.isInert || geometry.isAxHidden) {
                retire(); return
            }
            fun px(dp: Float) = (dp * density).roundToInt()
            val b = Rect(px(geometry.leftDp), px(geometry.topDp),
                px(geometry.leftDp + geometry.widthDp), px(geometry.topDp + geometry.heightDp))
            if (b.width() <= 0 || b.height() <= 0) continue
            val c = Rect(px(geometry.localClipLeftDp).coerceIn(0,b.width()),
                px(geometry.localClipTopDp).coerceIn(0,b.height()),
                px(geometry.localClipRightDp).coerceIn(0,b.width()),
                px(geometry.localClipBottomDp).coerceIn(0,b.height()))
            if (b.width() <= 0 || b.height() <= 0 || c.width() <= 0 || c.height() <= 0) continue
            frames.add(WearStockFrame(row, b, c))
        }
        if (frames.isEmpty()) { retire(); return }
        val id = list.id to list.generation
        val current = renderer
        if (listIdentity == id && current != null) {
            if (scene.wearCatalogOwnership.refresh(id.first,id.second,catalog.revision) { current.update(frames) }) { lastRefusal = null; return }
        }
        retire()
        val next = supplier.create(activity,callbacks)
        val attached = scene.wearCatalogOwnership.attach(id.first,id.second,catalog.revision) {
            if (!next.update(frames)) { null } else {
                root.addView(next.view, FrameLayout.LayoutParams(FrameLayout.LayoutParams.MATCH_PARENT, FrameLayout.LayoutParams.MATCH_PARENT))
                renderer = next
                listIdentity = id
                val detach: () -> Unit = {
                    root.removeView(next.view)
                    next.close()
                    if (renderer === next) { renderer = null; listIdentity = null }
                }
                detach
            }
        }
        if (!attached) { next.close(); refuse("exclusive stock ownership not admitted"); return }
        lastRefusal = null
        Log.i("ExactWearStock", "Native catalog mounted revision=${catalog.revision} list=${id.first} rows=${frames.size}")
        canvas.invalidate()
    }

    private var lastRefusal: String? = null
    private fun refuse(reason: String) {
        if (lastRefusal != reason) {
            Log.i("ExactWearStock","Stock catalog refused: $reason")
            lastRefusal = reason
        }
        retire()
    }
    private fun retire() = scene.wearCatalogOwnership.detach()
    override fun close() = retire()
}
