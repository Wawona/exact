package exact.android

import kotlin.math.abs

internal object WearViewportTest {
    fun run() {
        // Rectangular watches and phones retain their system insets.
        check(roundWearInset(false, 192f, 240f, 2f) == 0f)
        check(roundWearInset(false, 390f, 844f, 3f) == 0f)
        // Round profiles at different physical pixel densities.
        for ((w, h, density) in listOf(
            Triple(192f, 192f, 2f),
            Triple(227f, 227f, 2f),
            Triple(240f, 240f, 1f),
            Triple(160f, 160f, 2.75f),
            Triple(320f, 290f, 1f),
            Triple(290f, 320f, 1f),
        )) {
            val margin = roundWearInset(true, w, h, density)
            val diameter = maxOf(w, h).toDouble()
            val ideal = diameter * (1.0 - 1.0 / kotlin.math.sqrt(2.0)) * 0.5
            check(margin > 0f && margin >= ideal - 1e-4)
            check(margin - ideal < 1.0 / density + 1e-4)
            check(abs(margin * density - kotlin.math.round(margin * density)) < 1e-4)
            check(w > 2 * margin && h > 2 * margin)
            // A synthetic clipped circle can have its centre anywhere in this interval.
            // Verify the four content corners at both extremes of each coordinate.
            val radius = diameter / 2
            for (cx in listOf(w - radius, radius)) {
                for (cy in listOf(h - radius, radius)) {
                    for (x in listOf(margin.toDouble(), w - margin.toDouble())) {
                        for (y in listOf(margin.toDouble(), h - margin.toDouble())) {
                            check((x - cx) * (x - cx) + (y - cy) * (y - cy) <= radius * radius + 1e-3) {
                                "corner outside circular profile: ${w}x${h} at (${x},${y})"
                            }
                        }
                    }
                }
            }
        }
        // Native rotary scaling and clamping: sign, density, boundary and
        // invalid events are independently covered without a fake MotionEvent.
        check(rotaryWearOffset(100f, 300f, -1f, 48f, 2f) == 124f)
        check(rotaryWearOffset(100f, 300f, 1f, 48f, 2f) == 76f)
        check(rotaryWearOffset(290f, 300f, -2f, 48f, 2f) == 300f)
        check(rotaryWearOffset(10f, 300f, 2f, 48f, 2f) == 0f)
        check(rotaryWearOffset(0f, 300f, 1f, 48f, 2f) == null)
        check(rotaryWearOffset(300f, 300f, -1f, 48f, 2f) == null)
        check(rotaryWearOffset(100f, 300f, Float.NaN, 48f, 2f) == null)
        check(rotaryWearOffset(100f, 300f, 1f, 48f, 0f) == null)
        check(runCatching { roundWearInset(true, 0f, 192f, 2f) }.isFailure)
        check(runCatching { roundWearInset(true, 192f, Float.NaN, 2f) }.isFailure)
        check(runCatching { roundWearInset(true, 192f, 192f, 0f) }.isFailure)
    }

    @JvmStatic fun main(args: Array<String>) {
        run()
        println("Wear viewport: 11 profile/invalid-input and 8 rotary cases passed")
    }
}
