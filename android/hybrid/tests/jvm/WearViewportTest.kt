package exact.android

internal object WearViewportTest {
    fun run() {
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
        // Watches paint the dark surface even when the night bit is off.
        val day = android.content.res.Configuration.UI_MODE_NIGHT_NO
        val night = android.content.res.Configuration.UI_MODE_NIGHT_YES
        check(prefersDarkSurface(isWear = true, uiMode = day))
        check(prefersDarkSurface(isWear = true, uiMode = night))
        check(!prefersDarkSurface(isWear = false, uiMode = day))
        check(prefersDarkSurface(isWear = false, uiMode = night))
    }

    @JvmStatic fun main(args: Array<String>) {
        run()
        println("Wear viewport: 8 rotary and 4 dark-surface cases passed")
    }
}
