package exact.android

import android.content.Context
import android.content.pm.PackageManager
import android.content.res.Configuration

/** Device identity is derived from the system, never from a viewport dimension. */
internal fun Context.isWearDevice(): Boolean =
    (resources.configuration.uiMode and Configuration.UI_MODE_TYPE_MASK) == Configuration.UI_MODE_TYPE_WATCH ||
        packageManager.hasSystemFeature(PackageManager.FEATURE_WATCH)

/** Wear OS has no light theme: the stock Wear Material 3 colour scheme is dark
 * only, whatever the configuration's night bit says. Watches always paint the
 * dark surface; other devices follow the system night mode.
 */
internal fun prefersDarkSurface(isWear: Boolean, uiMode: Int): Boolean =
    isWear || (uiMode and Configuration.UI_MODE_NIGHT_MASK) == Configuration.UI_MODE_NIGHT_YES

/** Stock Wear Material 3 paints every screen on black (its colour scheme's
 * background), not the phone's tinted surface. A watch's dynamic palette keeps
 * its button and card containers and gets black for the page roles: `roles`
 * are indices into the dark scheme, which starts at `darkOffset`.
 */
internal fun IntArray.withBlackWearPage(darkOffset: Int, roles: IntArray): IntArray =
    copyOf().also { words -> roles.forEach { words[darkOffset + it] = WEAR_PAGE_ARGB } }

internal const val WEAR_PAGE_ARGB: Int = 0xFF000000.toInt()

/*
 * Round watches get no shape inset. The root fills the circle, as a Wear
 * TransformingLazyColumn does. Lists keep rows off the edge with their own
 * margins and the native Wear edge transformation in the stock renderer.
 * Only the system's bar and cutout insets apply on any edge.
 */

/** Android rotary events report AXIS_SCROLL in detents, scaled by the
 * platform's vertical scroll factor in pixels. Convert to Exact's dp offset
 * without a synthetic touch stream. Return null when the destination cannot
 * move, so a containing native or Exact scroll owner can handle the event.
 */
internal fun rotaryWearOffset(
    current: Float,
    maximum: Float,
    axisScroll: Float,
    factorPx: Float,
    density: Float,
): Float? {
    if (!current.isFinite() || !maximum.isFinite() || maximum < 0f ||
        !axisScroll.isFinite() || !factorPx.isFinite() || factorPx <= 0f ||
        !density.isFinite() || density <= 0f || axisScroll == 0f) return null
    val next = (current.toDouble() - axisScroll.toDouble() * factorPx / density)
        .coerceIn(0.0, maximum.toDouble()).toFloat()
    return next.takeIf { it != current }
}
