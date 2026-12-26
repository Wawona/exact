package exact.wear.material3

import android.app.Activity
import android.content.pm.PackageManager
import android.view.View
import android.view.ViewTreeObserver
import android.widget.FrameLayout
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Recomposer
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.ComposeView
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.ViewCompositionStrategy
import androidx.compose.ui.platform.createLifecycleAwareWindowRecomposer
import androidx.compose.ui.text.style.TextAlign
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.LifecycleRegistry
import androidx.lifecycle.ViewModelStore
import androidx.lifecycle.ViewModelStoreOwner
import androidx.lifecycle.setViewTreeLifecycleOwner
import androidx.lifecycle.setViewTreeViewModelStoreOwner
import androidx.savedstate.SavedStateRegistry
import androidx.savedstate.SavedStateRegistryController
import androidx.savedstate.SavedStateRegistryOwner
import androidx.savedstate.setViewTreeSavedStateRegistryOwner
import androidx.wear.compose.foundation.lazy.TransformingLazyColumn
import androidx.wear.compose.foundation.lazy.rememberTransformingLazyColumnState
import androidx.wear.compose.material3.AppScaffold
import androidx.wear.compose.material3.Button
import androidx.wear.compose.material3.CardDefaults
import androidx.wear.compose.material3.EdgeButton
import androidx.wear.compose.material3.EdgeButtonSize
import androidx.wear.compose.material3.ListHeader
import androidx.wear.compose.material3.ListHeaderDefaults
import androidx.wear.compose.material3.MaterialTheme
import androidx.wear.compose.material3.ScreenScaffold
import androidx.wear.compose.material3.SurfaceTransformation
import androidx.wear.compose.material3.Text
import androidx.wear.compose.material3.TitleCard
import androidx.wear.compose.material3.dynamicColorScheme
import androidx.wear.compose.material3.lazy.rememberTransformationSpec
import androidx.wear.compose.material3.lazy.transformedHeight

/** Generic values come from Contract. This provider has no app routes or machine data. */
data class WearScreenModel(
    val mode: String,
    val headline: String,
    val actionLabel: String = "",
    val cardTitle: String = "",
    val cardBody: String = "",
    val itemLabel: String = "",
) {
    init {
        require(mode in setOf("headline", "list"))
        require(headline.isNotBlank())
        if (mode == "headline") require(actionLabel.isNotBlank())
        else require(cardTitle.isNotBlank() && cardBody.isNotBlank() && itemLabel.isNotBlank())
    }
}

/**
 * Exact's Android host uses a platform Activity. Give this native view its own
 * bounded view-lifecycle/saved-state owner instead of manufacturing an Activity.
 * Contract remains the source of app state and navigation.
 */
class WearMaterialScreen(
    activity: Activity,
    private val onAction: () -> Unit,
    private val onSelected: (String) -> Unit,
) : AutoCloseable {
    private val owner = CompositionOwner()
    private var model: WearScreenModel? by mutableStateOf(null)
    private var closed = false
    private val focusChanged = ViewTreeObserver.OnWindowFocusChangeListener { syncLifecycle() }
    private var observer: ViewTreeObserver? = null

    private val compositionView = ComposeView(activity)
    private var recomposer: Recomposer? = null

    // Plain platform Activities have no AndroidX owner on their content root.
    // Establish an explicit native subtree parent before ComposeView attaches.
    // The window-aware recomposer uses this subtree's lifecycle and is cancelled
    // on detach; a later attach creates a fresh composition, preserving Contract state.
    val view: FrameLayout = object : FrameLayout(activity) {
        override fun onAttachedToWindow() {
            super.onAttachedToWindow()
            check(!closed && recomposer == null)
            val parent = createLifecycleAwareWindowRecomposer(lifecycle = owner.lifecycle)
            recomposer = parent
            compositionView.setParentCompositionContext(parent)
        }

        override fun onDetachedFromWindow() {
            super.onDetachedFromWindow()
            compositionView.disposeComposition()
            recomposer?.cancel()
            recomposer = null
        }
    }

    private val attachment = object : View.OnAttachStateChangeListener {
        override fun onViewAttachedToWindow(v: View) {
            observer = v.viewTreeObserver.also { it.addOnWindowFocusChangeListener(focusChanged) }
            syncLifecycle()
        }
        override fun onViewDetachedFromWindow(v: View) {
            removeFocusListener()
            if (!closed) owner.registry.currentState = Lifecycle.State.CREATED
        }
    }

    init {
        require(activity.packageManager.hasSystemFeature(PackageManager.FEATURE_WATCH)) {
            "Wear material provider requires a watch device profile"
        }
        view.setViewTreeLifecycleOwner(owner)
        view.setViewTreeSavedStateRegistryOwner(owner)
        view.setViewTreeViewModelStoreOwner(owner)
        compositionView.setViewCompositionStrategy(ViewCompositionStrategy.DisposeOnDetachedFromWindowOrReleasedFromPool)
        view.addView(compositionView, FrameLayout.LayoutParams(
            FrameLayout.LayoutParams.MATCH_PARENT, FrameLayout.LayoutParams.MATCH_PARENT,
        ))
        view.addOnAttachStateChangeListener(attachment)
        compositionView.setContent {
            model?.let { current ->
                WearNativeContent(current, onAction, onSelected)
            }
        }
    }

    fun update(next: WearScreenModel) {
        check(!closed)
        model = next
    }

    private fun removeFocusListener() {
        observer?.let { if (it.isAlive) it.removeOnWindowFocusChangeListener(focusChanged) }
        observer = null
    }

    private fun syncLifecycle() {
        if (closed) return
        owner.registry.currentState = when {
            !view.isAttachedToWindow -> Lifecycle.State.CREATED
            view.hasWindowFocus() -> Lifecycle.State.RESUMED
            else -> Lifecycle.State.STARTED
        }
    }

    override fun close() {
        if (closed) return
        closed = true
        removeFocusListener()
        view.removeOnAttachStateChangeListener(attachment)
        compositionView.disposeComposition()
        recomposer?.cancel()
        recomposer = null
        owner.registry.currentState = Lifecycle.State.DESTROYED
        owner.viewModelStore.clear()
    }
}

private class CompositionOwner : SavedStateRegistryOwner, ViewModelStoreOwner {
    val registry = LifecycleRegistry(this)
    private val saved = SavedStateRegistryController.create(this)
    override val lifecycle: Lifecycle get() = registry
    override val savedStateRegistry: SavedStateRegistry get() = saved.savedStateRegistry
    override val viewModelStore = ViewModelStore()
    init {
        saved.performAttach()
        saved.performRestore(null)
        registry.currentState = Lifecycle.State.CREATED
    }
}

@Composable
private fun WearNativeContent(model: WearScreenModel, action: () -> Unit, selected: (String) -> Unit) {
    val scheme = dynamicColorScheme(LocalContext.current) ?: MaterialTheme.colorScheme
    MaterialTheme(colorScheme = scheme) {
        AppScaffold {
            val scroll = rememberTransformingLazyColumnState()
            if (model.mode == "headline") {
                ScreenScaffold(
                    scrollState = scroll,
                    edgeButton = {
                        EdgeButton(onClick = action, buttonSize = EdgeButtonSize.ExtraSmall) {
                            Text(model.actionLabel)
                        }
                    },
                ) { padding ->
                    TransformingLazyColumn(state = scroll, contentPadding = padding) {
                        item {
                            ListHeader(
                                modifier = Modifier.fillMaxSize()
                                    .minimumVerticalContentPadding(ListHeaderDefaults.minimumTopListContentPadding),
                            ) {
                                Text(model.headline, modifier = Modifier.fillMaxWidth(), textAlign = TextAlign.Center)
                            }
                        }
                    }
                }
            } else {
                val transformation = rememberTransformationSpec()
                ScreenScaffold(scrollState = scroll) { padding ->
                    TransformingLazyColumn(state = scroll, contentPadding = padding) {
                        item {
                            ListHeader(
                                modifier = Modifier.fillMaxWidth()
                                    .transformedHeight(this, transformation)
                                    .minimumVerticalContentPadding(ListHeaderDefaults.minimumTopListContentPadding),
                                transformation = SurfaceTransformation(transformation),
                            ) { Text(model.headline) }
                        }
                        item {
                            TitleCard(
                                title = { Text(model.cardTitle) },
                                onClick = { selected("card") },
                                modifier = Modifier.fillMaxWidth().transformedHeight(this, transformation),
                                transformation = SurfaceTransformation(transformation),
                                colors = CardDefaults.cardColors(titleColor = MaterialTheme.colorScheme.tertiary),
                            ) { Text(model.cardBody) }
                        }
                        item {
                            Button(
                                label = { Text(model.itemLabel, modifier = Modifier.fillMaxWidth()) },
                                onClick = { selected("button") },
                                modifier = Modifier.fillMaxWidth().transformedHeight(this, transformation),
                                transformation = SurfaceTransformation(transformation),
                            )
                        }
                    }
                }
            }
        }
    }
}
