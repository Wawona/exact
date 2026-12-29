package exact.android

import android.graphics.drawable.Drawable
import android.graphics.drawable.InsetDrawable
import android.os.Build
import android.view.MotionEvent
import android.view.View
import android.view.accessibility.AccessibilityNodeInfo
import java.nio.ByteBuffer
import kotlin.math.abs
import kotlin.math.roundToInt

class ReorderSlotMeta(
    val rowNode: Int,
    val logicalIndex: Int,
    val key: String,
)

class ReorderListMeta(
    val node: Int,
    val listId: String,
    val group: String,
    val totalCount: Int,
    val slots: ArrayList<ReorderSlotMeta> = ArrayList(16),
)

class ReorderHandleMeta(
    val handleNode: Int,
    val rowNode: Int,
    val listNode: Int,
    val disabled: Boolean,
)

data class SceneEntry(
    val visit: Long,
    val nodeId: Int,
    val outlet: Int,
    val colX: Float,
    val colW: Float,
    val order: Int,
    val modalGroup: Int,
    val column: Int,
    val presentation: Int,
    val selected: Boolean,
    val backGuarded: Boolean,
    val isPlaceholder: Boolean,
    val isBackTop: Boolean = false,
    val isBackIncoming: Boolean = false,
)

internal fun SceneNode.readTextStyle(buf: ByteBuffer) {
    textColor = buf.int
    fontSize = buf.float
    fontWeight = buf.short.toInt() and 0xFFFF
    lineHeight = buf.float
    val alignment = buf.get().toInt()
    textAlign = alignment and 0x7F
    textFlags = buf.get().toInt() and 0xFF
    opacity = buf.float
    objectFit = buf.get().toInt() and 0xFF
    fontFamily = buf.short.toInt() and 0xFFFF
    maxLines = when {
        singleLine -> 1
        ellipsize -> buf.int.also { require(it > 1) }
        else -> 0
    }
    letterSpacing = if (alignment and 0x80 != 0) buf.float else 0f
}

internal fun accessibilityClassNameOf(node: SceneNode): String = when (node.role) {
    ROLE_BUTTON, ROLE_LINK, ROLE_MENUITEM -> "android.widget.Button"
    ROLE_TEXTBOX, ROLE_SEARCHBOX -> "android.widget.EditText"
    ROLE_CHECKBOX, ROLE_MENUITEM_CHECKBOX -> "android.widget.CheckBox"
    ROLE_SWITCH -> "android.widget.Switch"
    ROLE_RADIO, ROLE_MENUITEM_RADIO -> "android.widget.RadioButton"
    ROLE_SLIDER -> "android.widget.SeekBar"
    ROLE_PROGRESSBAR -> "android.widget.ProgressBar"
    ROLE_COMBOBOX, ROLE_SPINBUTTON -> "android.widget.Spinner"
    ROLE_TAB -> "android.widget.TabWidget"
    ROLE_LIST, ROLE_LISTBOX, ROLE_MENU -> "android.widget.ListView"
    ROLE_IMAGE -> "android.widget.ImageView"
    ROLE_HEADING, ROLE_TEXT -> "android.widget.TextView"
    else -> when {
        node.isEditable -> "android.widget.EditText"
        node.isPressable -> "android.widget.Button"
        node.isScrollable && node.maxScrollX > 0.5f && node.maxScrollY <= 0.5f ->
            "android.widget.HorizontalScrollView"
        node.isScrollable -> "android.widget.ScrollView"
        node.kind == KIND_TEXT -> "android.widget.TextView"
        node.kind == KIND_IMAGE -> "android.widget.ImageView"
        else -> "android.view.ViewGroup"
    }
}

internal fun isCheckableAccessibilityRole(role: Int): Boolean = when (role) {
    ROLE_CHECKBOX,
    ROLE_SWITCH,
    ROLE_RADIO,
    ROLE_MENUITEM_CHECKBOX,
    ROLE_MENUITEM_RADIO,
    -> true
    else -> false
}

internal fun applyAccessibilityNodeRoleAndRange(info: AccessibilityNodeInfo, node: SceneNode) {
    info.className = accessibilityClassNameOf(node)
    info.isHeading = node.role == ROLE_HEADING
    info.isSelected = node.isAxSelected || node.isAxPressed
    val checkable = isCheckableAccessibilityRole(node.role) || node.isAxChecked
    info.isCheckable = checkable
    if (checkable) {
        @Suppress("DEPRECATION")
        info.isChecked = node.isAxChecked
    }
    info.liveRegion = CanvasAccessibility.liveRegionModeOf(node)
    info.isContentInvalid = node.isAxInvalid
    if (Build.VERSION.SDK_INT >= 36) {
        info.expandedState = CanvasAccessibility.expandedStateOf(node)
    }
    if (node.isAxValued) {
        val pct = CanvasAccessibility.rangePercentOf(node)
        info.rangeInfo = if (Build.VERSION.SDK_INT >= 30) {
            AccessibilityNodeInfo.RangeInfo(
                AccessibilityNodeInfo.RangeInfo.RANGE_TYPE_PERCENT,
                0f,
                100f,
                pct,
            )
        } else {
            @Suppress("DEPRECATION")
            AccessibilityNodeInfo.RangeInfo.obtain(
                AccessibilityNodeInfo.RangeInfo.RANGE_TYPE_PERCENT,
                0f,
                100f,
                pct,
            )
        }
    } else if (node.role == ROLE_PROGRESSBAR && Build.VERSION.SDK_INT >= 36) {
        info.rangeInfo = AccessibilityNodeInfo.RangeInfo.INDETERMINATE
    }
}

internal data class FieldHints(
    val traits: Int,
    val placeholderColor: Int,
    val top: Float = 0f,
    val right: Float = 0f,
    val bottom: Float = 0f,
    val left: Float = 0f,
    val scrollMarginTop: Float = 0f,
    val scrollMarginBottom: Float = 0f,
)

internal const val SEARCH_BIT: Int = 1 shl 20

// Exact synthesizes its Android host without an R.id resource table. Reserve one
// private app action in package 0x7f, type 0 (not an assignable aapt resource
// type). It cannot equal Android's legacy bit actions or framework package 0x01
// resource IDs, and unlike View.generateViewId() it is stable and non-legacy.
internal const val EXACT_SEARCH_CLEAR_ACTION_ID: Int = 0x7f000001

internal data class SearchChrome(
    val showMagnifier: Boolean,
    val showClear: Boolean,
)

internal data class SearchChromeLayout(
    val showMagnifier: Boolean,
    val showClear: Boolean,
    val clearTouchWidthPx: Int,
    val clearLeadingInsetPx: Int = 0,
)

internal enum class ClearTouchOutcome {
    PASS,
    CONSUME,
    CLEAR,
}

internal enum class ClearDispatchMode {
    NONE,
    CHANGE_DRAFT,
    DEFER_TO_COMPOSITION_END,
    LIVE_NOW,
}

internal fun resolveClearDispatchMode(
    hasText: Boolean,
    changeOnlyMode: Boolean,
    inImeBatchEdit: Boolean,
): ClearDispatchMode = when {
    !hasText -> ClearDispatchMode.NONE
    changeOnlyMode -> ClearDispatchMode.CHANGE_DRAFT
    inImeBatchEdit -> ClearDispatchMode.DEFER_TO_COMPOSITION_END
    else -> ClearDispatchMode.LIVE_NOW
}

/**
 * Owned touch-stream state machine for the trailing search clear target.
 * Once a single-pointer DOWN is claimed on clear, every event through UP/CANCEL is consumed
 * so cancelled/out-of-bounds sequences never leak into native EditText selection or clicks.
 */
internal class SearchClearTouch {
    companion object {
        internal const val ACTION_DOWN = 0
        internal const val ACTION_UP = 1
        internal const val ACTION_MOVE = 2
        internal const val ACTION_CANCEL = 3
        internal const val ACTION_POINTER_DOWN = 5
        internal const val ACTION_POINTER_UP = 6
    }

    internal var activePointerId: Int = -1
        private set
    private var armed: Boolean = false
    private var downX: Float = 0f
    private var downY: Float = 0f

    val isOwning: Boolean get() = activePointerId != -1

    fun reset() {
        activePointerId = -1
        armed = false
    }

    // A visual/state change disarms the click, not the owned stream.
    // A later UP or CANCEL must still be consumed by this same owner.
    fun disarm() {
        armed = false
    }

    fun step(
        actionMasked: Int,
        actionPointerId: Int,
        pointerCount: Int,
        pointerIndexPresent: Boolean,
        x: Float,
        y: Float,
        canClear: Boolean,
        inHit: Boolean,
        inClip: Boolean,
        touchSlopPx: Int,
    ): ClearTouchOutcome {
        // A fresh DOWN begins a new Android stream even if an old view was
        // hidden without a terminal event; never transfer an old UP to EditText.
        if (actionMasked == ACTION_DOWN && isOwning) reset()
        if (!isOwning) {
            if (actionMasked == ACTION_DOWN &&
                actionPointerId >= 0 && pointerIndexPresent && pointerCount == 1 &&
                canClear &&
                inClip &&
                inHit
            ) {
                activePointerId = actionPointerId
                armed = true
                downX = x
                downY = y
                return ClearTouchOutcome.CONSUME
            }
            return ClearTouchOutcome.PASS
        }
        val slop = touchSlopPx.coerceAtLeast(0).toFloat()
        return when (actionMasked) {
            ACTION_POINTER_DOWN -> {
                armed = false
                ClearTouchOutcome.CONSUME
            }
            ACTION_POINTER_UP -> {
                if (actionPointerId == activePointerId) armed = false
                ClearTouchOutcome.CONSUME
            }
            ACTION_MOVE -> {
                if (armed && (
                        !canClear || !pointerIndexPresent || !inClip || !inHit ||
                            abs(x - downX) > slop || abs(y - downY) > slop
                        )
                ) {
                    armed = false
                }
                ClearTouchOutcome.CONSUME
            }
            ACTION_CANCEL -> {
                reset()
                ClearTouchOutcome.CONSUME
            }
            ACTION_UP -> {
                val fire = armed &&
                    canClear &&
                    pointerIndexPresent &&
                    actionPointerId == activePointerId &&
                    inClip &&
                    inHit &&
                    abs(x - downX) <= slop &&
                    abs(y - downY) <= slop
                reset()
                if (fire) ClearTouchOutcome.CLEAR else ClearTouchOutcome.CONSUME
            }
            else -> {
                if (!canClear) armed = false
                ClearTouchOutcome.CONSUME
            }
        }
    }
}

/** The visible portion of the actual trailing slot must admit a full target. */
internal fun hasVisibleClearTarget(
    width: Int, height: Int, span: Int, rtl: Boolean, minTouch: Int,
    clipLeft: Int = 0, clipTop: Int = 0, clipRight: Int = width, clipBottom: Int = height,
): Boolean {
    if (width <= 0 || height <= 0 || span !in 1..width || minTouch <= 0) return false
    val start = if (rtl) 0 else width - span
    val end = if (rtl) span else width
    val visibleWidth = minOf(end, clipRight) - maxOf(start, clipLeft)
    val visibleHeight = minOf(height, clipBottom) - maxOf(0, clipTop)
    return visibleWidth >= minTouch && visibleHeight >= minTouch
}

/**
 * Keep the clear action accessible even when visual chrome cannot fit. The
 * visual target must reserve its complete 48dp span in the drawable's own
 * compound padding, never claim spare width that still belongs to the caret.
 */
internal fun resolveSearchChromeLayout(
    chrome: SearchChrome,
    viewWidthPx: Int,
    viewHeightPx: Int,
    paddingStartPx: Int,
    paddingEndPx: Int,
    magWidthPx: Int,
    clearWidthPx: Int,
    drawableGapPx: Int,
    minTouchPx: Int,
    minCaretPx: Int = minTouchPx,
): SearchChromeLayout {
    if (!chrome.showMagnifier || viewWidthPx <= 0 || viewHeightPx <= 0 ||
        minTouchPx <= 0 || minCaretPx <= 0
    ) return SearchChromeLayout(false, false, 0)

    val startPad = paddingStartPx.coerceAtLeast(0)
    val endPad = paddingEndPx.coerceAtLeast(0)
    val gap = drawableGapPx.coerceAtLeast(0)
    val baseInner = viewWidthPx - startPad - endPad
    val showMag = magWidthPx > 0 && baseInner >= magWidthPx + gap + minCaretPx
    val magReserve = if (showMag) magWidthPx + gap else 0
    val naturalClearSpan = endPad + clearWidthPx + gap
    val clearInset = (minTouchPx - naturalClearSpan).coerceAtLeast(0)
    val clearReserve = clearWidthPx + gap + clearInset
    val showClear = chrome.showClear && clearWidthPx > 0 &&
        viewHeightPx >= minTouchPx &&
        baseInner >= magReserve + clearReserve + minCaretPx
    return SearchChromeLayout(
        showMag, showClear,
        if (showClear) endPad + clearReserve else 0,
        if (showClear) clearInset else 0,
    )
}

/**
 * Resolve stock Android search chrome solely from the explicit `FieldHints.search` wire bit
 * (`input type="search"`). Never infers search from labels, placeholders, width, or IME hints.
 */
internal fun resolveSearchChrome(
    traits: Int,
    isFieldBare: Boolean,
    isMultiline: Boolean,
    isSecure: Boolean,
    hasText: Boolean,
    isDisabled: Boolean,
    isReadonly: Boolean,
    isAxHidden: Boolean,
): SearchChrome {
    val isSearch = (traits and SEARCH_BIT) != 0
    val showMagnifier = isSearch && !isFieldBare && !isMultiline && !isSecure
    val showClear = showMagnifier && hasText && !isDisabled && !isReadonly && !isAxHidden
    return SearchChrome(showMagnifier = showMagnifier, showClear = showClear)
}

internal fun isInEndDrawableHit(
    viewWidthPx: Int,
    drawableWidthPx: Int,
    touchX: Float,
    isRtl: Boolean,
    targetSpanPx: Int,
): Boolean {
    if (viewWidthPx <= 0 || drawableWidthPx <= 0 ||
        targetSpanPx <= 0 || targetSpanPx > viewWidthPx
    ) return false
    val span = targetSpanPx.toFloat()
    return if (isRtl) {
        touchX >= 0f && touchX < span
    } else {
        touchX < viewWidthPx.toFloat() && touchX >= (viewWidthPx - span).toFloat()
    }
}

private fun safeSearchDimension(actual: Int, planned: Int): Int = when {
    actual <= 0 -> 0
    planned <= 0 -> actual
    else -> minOf(actual, planned)
}

internal fun ExactFieldHost.syncSearchChrome(
    binding: ExactFieldHost.FieldBinding,
    node: SceneNode,
    axHidden: Boolean,
    tint: Int,
    density: Float,
) {
    val traits = node.fieldHints?.traits ?: 0
    val chrome = resolveSearchChrome(
        traits = traits,
        isFieldBare = node.isFieldBare,
        isMultiline = node.isFieldMultiline,
        isSecure = (traits and (1 shl 17)) != 0,
        hasText = (binding.view.text?.length ?: 0) > 0,
        isDisabled = node.isDisabled,
        isReadonly = node.isReadonlyField,
        isAxHidden = axHidden,
    )
    binding.searchEligible = chrome.showMagnifier
    binding.searchClearEligible = chrome.showClear
    val viewW = safeSearchDimension(binding.view.width, binding.widthPx)
    val viewH = safeSearchDimension(binding.view.height, binding.heightPx)
    applySearchDrawables(binding, chrome, viewW, viewH, tint, density)
}

internal fun ExactFieldHost.updateSearchClear(binding: ExactFieldHost.FieldBinding) {
    val showClear = binding.searchEligible &&
        (binding.view.text?.length ?: 0) > 0 &&
        !binding.isDisabled &&
        !binding.isReadonly &&
        !binding.isAxHidden
    binding.searchClearEligible = showClear
    val viewW = safeSearchDimension(binding.view.width, binding.widthPx)
    val viewH = safeSearchDimension(binding.view.height, binding.heightPx)
    applySearchDrawables(
        binding,
        SearchChrome(binding.searchEligible, showClear),
        viewW,
        viewH,
        binding.searchIconColor,
        binding.view.context.resources.displayMetrics.density,
    )
}

private fun applySearchDrawables(
    binding: ExactFieldHost.FieldBinding,
    chrome: SearchChrome,
    viewW: Int,
    viewH: Int,
    tint: Int,
    density: Float,
) {
    val edit = binding.view
    // Never touch an ordinary editor's native drawables or padding. Only
    // remove a previous search presentation that this adapter installed.
    if (!chrome.showMagnifier && !binding.searchMagnifier && !binding.searchClear &&
        edit.clearTouchWidthPx == 0
    ) {
        binding.searchIconColor = tint
        return
    }
    val tintChanged = binding.searchIconColor != tint
    fun icon(cached: Drawable?, resId: Int, save: (Drawable) -> Unit): Drawable? {
        val drawable = cached ?: edit.context.getDrawable(resId)?.mutate()?.also {
            it.setTint(tint)
            save(it)
        }
        if (cached != null && tintChanged) drawable?.setTint(tint)
        return drawable
    }
    val mag = if (chrome.showMagnifier) {
        icon(binding.searchMagnifierDrawable, android.R.drawable.ic_menu_search) {
            binding.searchMagnifierDrawable = it
        }
    } else {
        null
    }
    val clr = if (chrome.showClear) {
        icon(binding.searchClearDrawable, android.R.drawable.ic_menu_close_clear_cancel) {
            binding.searchClearDrawable = it
        }
    } else {
        null
    }
    val gap = (6f * density).roundToInt()
    val minTouch = (48f * density).roundToInt().coerceAtLeast(1)
    val rtl = edit.layoutDirection == View.LAYOUT_DIRECTION_RTL
    val prospective = resolveSearchChromeLayout(
        chrome = chrome,
        viewWidthPx = viewW,
        viewHeightPx = viewH,
        paddingStartPx = edit.paddingStart,
        paddingEndPx = edit.paddingEnd,
        magWidthPx = mag?.intrinsicWidth ?: 0,
        clearWidthPx = clr?.intrinsicWidth ?: 0,
        drawableGapPx = gap,
        minTouchPx = minTouch,
    )
    val clip = edit.viewportClip
    val layout = if (prospective.showClear && !hasVisibleClearTarget(
            viewW, viewH, prospective.clearTouchWidthPx, rtl, minTouch,
            clip?.left ?: 0, clip?.top ?: 0, clip?.right ?: viewW, clip?.bottom ?: viewH,
        )
    ) prospective.copy(showClear = false, clearTouchWidthPx = 0, clearLeadingInsetPx = 0)
    else prospective
    if (binding.searchMagnifier == layout.showMagnifier &&
        binding.searchClear == layout.showClear &&
        binding.searchIconColor == tint &&
        edit.clearTouchWidthPx == layout.clearTouchWidthPx &&
        binding.searchClearInsetPx == layout.clearLeadingInsetPx &&
        binding.searchClearRtl == rtl &&
        (if (!layout.showMagnifier && !layout.showClear) binding.searchPreviousDrawables == null
        else binding.searchPreviousDrawables != null && edit.compoundDrawablePadding == gap) &&
        !tintChanged
    ) {
        return
    }
    binding.searchMagnifier = layout.showMagnifier
    // Reconfigured/removed targets cannot fire an old touch, but an owned
    // stream must keep swallowing MOVE/UP/CANCEL until it ends.
    if (binding.searchClear != layout.showClear ||
        edit.clearTouchWidthPx != layout.clearTouchWidthPx ||
        binding.searchClearInsetPx != layout.clearLeadingInsetPx ||
        binding.searchClearRtl != rtl
    ) edit.clearTouch.disarm()
    binding.searchClear = layout.showClear
    binding.searchIconColor = tint
    binding.searchClearInsetPx = layout.clearLeadingInsetPx
    binding.searchClearRtl = rtl
    edit.hasSearchClear = layout.showClear
    edit.clearTouchWidthPx = layout.clearTouchWidthPx
    if (!layout.showMagnifier && !layout.showClear) {
        val previous = binding.searchPreviousDrawables
        if (previous != null) {
            binding.searchPreviousDrawables = null
            edit.setCompoundDrawablesRelative(previous[0], previous[1], previous[2], previous[3])
            edit.compoundDrawablePadding = binding.searchPreviousDrawablePadding
        }
        return
    }
    if (binding.searchPreviousDrawables == null) {
        val previous = edit.compoundDrawablesRelative
        binding.searchPreviousDrawables = arrayOf(previous[0], previous[1], previous[2], previous[3])
        binding.searchPreviousDrawablePadding = edit.compoundDrawablePadding
    }
    if (edit.compoundDrawablePadding != gap) edit.compoundDrawablePadding = gap
    val paddedClear = if (layout.showClear) clr?.let {
        val inset = layout.clearLeadingInsetPx
        // The transparent inset is on the text-facing side in both directions.
        // TextView reserves it in compoundPaddingEnd, so no caret area is stolen.
        if (inset == 0) it else InsetDrawable(
            it, if (rtl) 0 else inset, 0, if (rtl) inset else 0, 0,
        )
    } else null
    edit.setCompoundDrawablesRelativeWithIntrinsicBounds(
        if (layout.showMagnifier) mag else null,
        null,
        paddedClear,
        null,
    )
}

internal fun ExactFieldHost.ExactEditText.handleSearchClearTouch(event: MotionEvent): ClearTouchOutcome {
    val clear = compoundDrawablesRelative[2]
    val actionPointerId = if (event.actionIndex in 0 until event.pointerCount) {
        event.getPointerId(event.actionIndex)
    } else -1
    val trackedId = if (clearTouch.isOwning && event.actionMasked != MotionEvent.ACTION_DOWN) {
        clearTouch.activePointerId
    } else actionPointerId
    val idx = event.findPointerIndex(trackedId)
    val x = if (idx >= 0) event.getX(idx) else 0f
    val y = if (idx >= 0) event.getY(idx) else 0f
    val clip = viewportClip
    val inClip = clip == null || (x >= clip.left && x < clip.right && y >= clip.top && y < clip.bottom)
    val inHit = clear != null &&
        y >= 0f && y < height.toFloat() &&
        isInEndDrawableHit(
            width,
            clear.bounds.width(),
            x,
            layoutDirection == View.LAYOUT_DIRECTION_RTL,
            // Refuse stale geometry rather than expanding into live text.
            if (clearTouchWidthPx <= compoundPaddingEnd) clearTouchWidthPx else 0,
        )
    val minTouch = (48f * resources.displayMetrics.density).roundToInt().coerceAtLeast(1)
    val canClear = hasSearchClear && onClearSearch != null && isEnabled && isShown &&
        !axHidden && clear != null && height >= minTouch && clearTouchWidthPx >= minTouch &&
        clearTouchWidthPx <= compoundPaddingEnd &&
        hasVisibleClearTarget(
            width, height, clearTouchWidthPx, layoutDirection == View.LAYOUT_DIRECTION_RTL, minTouch,
            clip?.left ?: 0, clip?.top ?: 0, clip?.right ?: width, clip?.bottom ?: height,
        )
    val slop = android.view.ViewConfiguration.get(context).scaledTouchSlop
    return clearTouch.step(
        actionMasked = event.actionMasked,
        actionPointerId = actionPointerId,
        pointerCount = event.pointerCount,
        pointerIndexPresent = idx >= 0,
        x = x,
        y = y,
        canClear = canClear,
        inHit = inHit,
        inClip = inClip,
        touchSlopPx = slop,
    )
}

internal fun ByteBuffer.readFieldHints(tag: Int): FieldHints {
    if (tag == 7) {
        val traits = int
        val imagePadding = float
        return FieldHints(traits, 0, float, float, float, float, scrollMarginTop = imagePadding)
    }
    val traits = int
    val color = int
    val above = if (tag >= 5) float else 0f
    val below = if (tag >= 5) float else 0f
    return if (tag == 3 || tag == 6) {
        FieldHints(traits, color, float, float, float, float, above, below)
    } else {
        FieldHints(traits, color, scrollMarginTop = above, scrollMarginBottom = below)
    }
}

internal fun SceneState.beginFieldMounts(whole: Boolean): Map<Int, Int>? {
    autofocusRequests = null
    // A theme refresh replaces the scene objects without remounting the editors.
    if (!whole || editableIds.isEmpty()) return null
    return editableIds.associateWith { nodes.getValue(it).generation }
}

internal fun SceneState.takeAutofocus(live: Set<Int>): Int? {
    val requests = autofocusRequests ?: return null
    autofocusRequests = null
    return requests.firstOrNull { id ->
        val node = nodes.getValue(id)
        id in live && !node.isDisabled && !node.isReadonlyField && !isEffectivelyAxHidden(id)
    }
}

internal class SavedScroll(
    val gen: Int,
    val x: Float,
    val y: Float,
)

// Only nodes with an authored position need a record. The requested value
// stays independent of the clamped offset and any subsequent user swipe.
internal class ScrollRequest(
    val generation: Int,
    val left: Float?,
    val top: Float?,
    val stamp: Long,
    val across: Boolean,
    previous: ScrollRequest?,
) {
    val writeX = left != null && left != previous?.left
    var writeY = top != null && top != previous?.top
    var reportDue: Boolean = previous != null && previous.across == across && previous.reportDue
}

internal fun SceneState.wroteScroll(id: Int, across: Boolean): Boolean {
    val request = scrollRequests?.get(id) ?: return false
    return request.stamp == applyStamp && (if (across) request.writeX else request.writeY)
}

// A pending owner still needs a report if the new value clamps to the
// same offset. Resample at delivery, just as for owners already queued.
internal fun SceneState.replaceDeferredScroll(id: Int, generation: Int, across: Boolean): Boolean {
    if (!wroteScroll(id, across)) return false
    scrollRequests?.get(id)?.takeIf { it.generation == generation && it.across == across }?.reportDue = true
    return true
}

// A glide owns both axes. Preserve the final report if the app wrote only the other one.
internal inline fun SceneState.interruptScroll(id: Int, across: Boolean, glide: Boolean, stop: (Boolean) -> Unit) {
    if (wroteScroll(id, across) || (glide && wroteScroll(id, !across))) {
        val written = wroteScroll(id, nodes[id]?.reportsScrollX == true)
        if (written) scrollRequests?.get(id)?.reportDue = true
        stop(glide && !written)
    }
}

internal fun SceneState.readScrollRequest(node: SceneNode, geometry: Int, buf: ByteBuffer): ScrollRequest? {
    if (geometry and 12 == 0) {
        scrollRequests?.remove(node.id)
        return null
    }
    val left = if (geometry and 4 != 0) buf.float else null
    val top = if (geometry and 8 != 0) buf.float else null
    check(node.isScrollable && left?.isFinite() != false && top?.isFinite() != false)
    val requests = scrollRequests ?: HashMap<Int, ScrollRequest>().also { scrollRequests = it }
    val previous = requests[node.id]?.takeIf { it.generation == node.generation }
    return ScrollRequest(node.generation, left, top, applyStamp, node.reportsScrollX, previous).also { requests[node.id] = it }
}

internal fun SceneNode.applyScrollBounds(saved: SavedScroll?, request: ScrollRequest?, deferY: Boolean): Boolean {
    if (saved != null && saved.gen == generation) {
        scrollX = saved.x
        scrollY = saved.y
    }
    val beforeX = scrollX
    val beforeY = scrollY
    if (request?.writeX == true) scrollX = checkNotNull(request.left)
    if (request?.writeY == true) scrollY = checkNotNull(request.top)
    scrollX = scrollX.coerceIn(0f, maxScrollX)
    if (!deferY || request?.writeY == true) scrollY = scrollY.coerceIn(0f, maxScrollY)
    if (request != null) {
        if (reportsScrollX && request.writeX && scrollX != beforeX) request.reportDue = true
        if (!reportsScrollX && request.writeY && scrollY != beforeY) request.reportDue = true
    }
    return scrollX != beforeX || scrollY != beforeY
}

// A distant write can leave all mounted rows outside the viewport. Queue
// the owner so a reveal in this publication can still change its offset.
internal fun SceneState.queueScrollWrites(
    pending: LinkedHashMap<Int, Pair<Int, Boolean>>?, root: Int,
): LinkedHashMap<Int, Pair<Int, Boolean>>? {
    var reports = pending
    for ((id, request) in scrollRequests ?: return reports) {
        if (!request.reportDue) continue
        val node = nodes[id] ?: continue
        if (!canReplayScroll(node, root)) continue
        request.reportDue = false
        // Placement reports authored vertical writes when it commits the mount.
        if (LIST_PLACEMENT && !node.reportsScrollX && placements.owns(node)) continue
        if (reports == null) reports = LinkedHashMap()
        reports[id] = request.generation to node.reportsScrollX
    }
    return reports
}

// Only the canvas that presents the entire chain can settle a scroll.
internal inline fun SceneState.walkScrollChain(start: SceneNode, root: Int, visit: (SceneNode) -> Unit): Boolean {
    var node = start
    var depth = 0
    while (true) {
        if (node.isCovered || node.inert || node.opacity <= 0f || ++depth > nodes.size) return false
        if (node.isDialogRoot && node.id != root) return false
        visit(node)
        if (root != 0 && node.id == root) return true
        if (node.parentId == 0) return root == 0 && node.id in roots
        node = nodes[node.parentId] ?: return false
    }
}

// An immediate send for another owner leaves the quiet drag deferred until it settles.
internal fun MutableMap<Int, Pair<Int, Boolean>>.nextDeferred(
    current: Int, generation: Int, across: Boolean, incoming: Int, defer: Boolean,
): Int {
    remove(incoming)
    if (!defer) return if (current == incoming) 0 else current
    if (current != incoming && current != 0) put(current, generation to across)
    return incoming
}

internal fun SceneState.canReplayScroll(node: SceneNode, root: Int): Boolean =
    node.isScrollable && node.width > 0f && node.height > 0f && walkScrollChain(node, root) {}

internal fun SceneState.takePendingScroll(pending: MutableMap<Int, Pair<Int, Boolean>>, root: Int): SceneNode? {
    val entries = pending.entries.iterator()
    while (entries.hasNext()) {
        val (id, report) = entries.next()
        entries.remove()
        val node = nodes[id] ?: continue
        val (generation, across) = report
        if (node.generation == generation && node.reportsScrollX == across &&
            !ExactCanvasView.isUnboundedQuiet(node.quietLo, node.quietHi) &&
            canReplayScroll(node, root)
        ) return node
    }
    return null
}
