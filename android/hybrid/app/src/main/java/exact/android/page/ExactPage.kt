package exact.android

import exact.android.power.WakeActivity

internal const val EXACT_PAGE = true

internal object PageNative {
    @JvmStatic external fun set(handle: Long, nowMs: Long, focused: Boolean, hidden: Boolean): Boolean
    @JvmStatic external fun setPlatform(handle: Long, nowMs: Long, isWatch: Boolean): Boolean
}

/** Only windows that read visibility or focus need lifecycle callbacks. */
open class PageActivity : WakeActivity() {
    private var started = false
    private lateinit var publish: (focused: Boolean, hidden: Boolean) -> Unit

    internal fun bindPage(
        owner: OwnerGate,
        handleProvider: () -> Long,
        elapsedMs: () -> Long,
        onChanged: () -> Unit,
    ) {
        // The native boot call publishes immutable device identity before opening the route.
        // Lifecycle notifications convey only focus/visibility, never reclassify a session.
        publish = { focused, hidden ->
            owner.post {
                if (owner.isClosed()) return@post
                val handle = handleProvider()
                if (handle == 0L) return@post
                if (PageNative.set(handle, elapsedMs(), focused, hidden)) onChanged()
            }
        }
    }

    override fun onStart() {
        super.onStart()
        started = true
        publish(hasWindowFocus(), false)
    }

    override fun onStop() {
        started = false
        publish(false, true)
        super.onStop()
    }

    override fun onWindowFocusChanged(hasFocus: Boolean) {
        super.onWindowFocusChanged(hasFocus)
        if (started) publish(hasFocus, false)
    }
}
