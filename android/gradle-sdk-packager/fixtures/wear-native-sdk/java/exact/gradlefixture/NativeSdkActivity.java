package exact.gradlefixture;

import android.app.Activity;
import android.os.Bundle;
import exact.wear.material3.WearMaterialScreen;
import exact.wear.material3.WearScreenModel;
import kotlin.Unit;

/** Packaging fixture only: uses the actual reusable SDK provider, not the Exact runtime. */
public final class NativeSdkActivity extends Activity {
    private WearMaterialScreen view;
    @Override public void onCreate(Bundle state) {
        super.onCreate(state);
        view = new WearMaterialScreen(this, () -> Unit.INSTANCE, value -> Unit.INSTANCE);
        view.update(new WearScreenModel("headline", "Native SDK assembly fixture",
            "Continue", "", "", ""));
        setContentView(view.getView());
    }
    @Override public void onDestroy() {
        if (view != null) view.close();
        super.onDestroy();
    }
}
