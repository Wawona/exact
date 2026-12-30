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
        // A watch's dark page roles are black; light roles and other dark roles are kept.
        val words = IntArray(24) { 0x11000000 + it }
        val wear = words.withBlackWearPage(12, intArrayOf(3, 6))
        check(wear[15] == WEAR_PAGE_ARGB && wear[18] == WEAR_PAGE_ARGB)
        check((0 until 24).filter { it != 15 && it != 18 }.all { wear[it] == words[it] })
        check(words[15] == 0x11000000 + 15) { "the system palette is not changed in place" }
    }

    @JvmStatic fun main(args: Array<String>) {
        run()
        println("Wear viewport: 8 rotary, 4 dark-surface and 3 black-page cases passed")
    }
}
