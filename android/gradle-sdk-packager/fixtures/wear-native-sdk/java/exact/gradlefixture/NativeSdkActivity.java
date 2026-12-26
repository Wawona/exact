package exact.gradlefixture;

import android.app.Activity;
import android.os.Bundle;
import android.view.ViewGroup;
import android.widget.FrameLayout;
import exact.wear.material3.WearMaterialScreen;
import exact.wear.material3.WearScreenModel;
import kotlin.Unit;

/** Actual native SDK regression fixture under a separate plain Activity content root. */
public final class NativeSdkActivity extends Activity {
    private WearMaterialScreen view;
    private FrameLayout root;
    @Override public void onCreate(Bundle state) {
        super.onCreate(state);
        root = new FrameLayout(this);
        setContentView(root);
        view = new WearMaterialScreen(this, () -> {
            // Exercise a real detach and reattach of the same native view.
            root.post(() -> {
                root.removeView(view.getView());
                view.update(new WearScreenModel("list", "Reattached native SDK", "",
                "Lifecycle survived", "Native Material3 content", "Done"));
                root.addView(view.getView(), new FrameLayout.LayoutParams(
                    ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT));
            });
            return Unit.INSTANCE;
        }, value -> Unit.INSTANCE);
        view.update(new WearScreenModel("headline", "Nested native SDK fixture",
            "Continue", "", "", ""));
        root.addView(view.getView(), new FrameLayout.LayoutParams(
            ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT));
    }
    @Override public void onDestroy() {
        if (view != null) view.close();
        super.onDestroy();
    }
}
