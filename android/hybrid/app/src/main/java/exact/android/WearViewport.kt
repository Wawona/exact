package exact.android

import android.content.Context
import android.content.pm.PackageManager
import android.content.res.Configuration
import kotlin.math.ceil

/** Device identity is derived from the system, never from a viewport dimension. */
internal fun Context.isWearDevice(): Boolean =
    (resources.configuration.uiMode and Configuration.UI_MODE_TYPE_MASK) == Configuration.UI_MODE_TYPE_WATCH ||
        packageManager.hasSystemFeature(PackageManager.FEATURE_WATCH)

/**
 * Conservative rectangular content inset for a circular screen. Use the major
 * diameter so the rectangle is inside the circle even if the minor axis is
 * shortened by a clipped edge. This is not a curved scrolling-list layout.
 * Insets are rounded inward on the actual pixel grid.
 */
internal fun roundWearInset(
    roundWatch: Boolean,
    widthDp: Float,
    heightDp: Float,
    density: Float,
): Float {
    if (!roundWatch) return 0f
    require(widthDp.isFinite() && widthDp > 0f && heightDp.isFinite() && heightDp > 0f)
    require(density.isFinite() && density > 0f)
    // A square whose corners touch a circle has side diameter / sqrt(2).
    val diameter = maxOf(widthDp, heightDp).toDouble()
    return (ceil(diameter * (1.0 - 1.0 / kotlin.math.sqrt(2.0)) * 0.5 * density) / density).toFloat()
}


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
