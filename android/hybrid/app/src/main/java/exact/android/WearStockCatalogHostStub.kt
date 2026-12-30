package exact.android
import android.app.Activity
import android.widget.FrameLayout
@Suppress("UNUSED_PARAMETER")
internal class WearStockCatalogHost(activity: Activity, root: FrameLayout, scene: SceneState,
    canvas: ExactCanvasView, press: (Long,Int,Int)->Unit) : AutoCloseable {
    fun sync() {}
    override fun close() {}
}
