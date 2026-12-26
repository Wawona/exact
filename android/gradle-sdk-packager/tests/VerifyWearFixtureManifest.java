import java.nio.file.Path;
import java.util.HashSet;
import java.util.Set;
import javax.xml.parsers.DocumentBuilderFactory;
import org.w3c.dom.Element;
import org.w3c.dom.Node;

/** Independently audit the actual merged binary manifest's decoded XML. This
 * fixture policy does not authorize these components in another app. */
public class VerifyWearFixtureManifest {
    private static final String ANDROID = "http://schemas.android.com/apk/res/android";
    private static final String PKG = "dev.exact.weargradlefixture";
    private static String attr(Element e, String name) { return e.getAttributeNS(ANDROID, name); }
    private static Set<Element> children(Element e, String name) {
        Set<Element> result = new HashSet<>();
        for (Node n = e.getFirstChild(); n != null; n = n.getNextSibling())
            if (n instanceof Element c && c.getTagName().equals(name)) result.add(c);
        return result;
    }
    private static Element only(Element e, String tag) {
        Set<Element> nodes = children(e, tag);
        require(nodes.size() == 1, tag + " must appear exactly once");
        return nodes.iterator().next();
    }
    private static void require(boolean value, String why) {
        if (!value) throw new IllegalStateException(why);
    }
    public static void main(String[] args) throws Exception {
        var factory = DocumentBuilderFactory.newInstance();
        factory.setNamespaceAware(true);
        factory.setFeature("http://apache.org/xml/features/disallow-doctype-decl", true);
        factory.setFeature("http://xml.org/sax/features/external-general-entities", false);
        factory.setFeature("http://xml.org/sax/features/external-parameter-entities", false);
        var root = factory.newDocumentBuilder().parse(Path.of(args[0]).toFile()).getDocumentElement();
        require(root.getTagName().equals("manifest") && root.getAttribute("package").equals(PKG), "package mismatch");
        Element sdk = only(root, "uses-sdk");
        require(attr(sdk, "minSdkVersion").equals("29") && attr(sdk, "targetSdkVersion").equals("36"), "SDK mismatch");
        String privatePermission = PKG + ".DYNAMIC_RECEIVER_NOT_EXPORTED_PERMISSION";
        Element permission = only(root, "permission");
        require(attr(permission, "name").equals(privatePermission) &&
                Set.of("signature","0x2","2").contains(attr(permission, "protectionLevel")), "unexpected permission declaration");
        require(attr(only(root, "uses-permission"), "name").equals(privatePermission), "unexpected permission request");
        require(children(root, "uses-permission-sdk-23").isEmpty() && children(root, "queries").isEmpty(), "unexpected permission/query");
        Element app = only(root, "application");
        require(attr(app, "appComponentFactory").equals("androidx.core.app.CoreComponentFactory"), "app factory lost");
        Element activity = only(app, "activity");
        require(attr(activity, "name").equals("exact.gradlefixture.NativeSdkActivity") &&
                attr(activity, "exported").equals("true"), "launch activity mismatch");
        require(children(app, "activity-alias").isEmpty() && children(app, "service").isEmpty(), "unexpected component");
        Element provider = only(app, "provider");
        require(attr(provider, "name").equals("androidx.startup.InitializationProvider") &&
                attr(provider, "authorities").equals(PKG + ".androidx-startup") &&
                attr(provider, "exported").equals("false"), "startup provider mismatch");
        Set<String> initializers = new HashSet<>();
        for (Element meta : children(provider, "meta-data")) {
            require(attr(meta, "value").equals("androidx.startup"), "initializer type mismatch");
            require(initializers.add(attr(meta, "name")), "duplicate startup initializer");
        }
        require(initializers.equals(Set.of("androidx.emoji2.text.EmojiCompatInitializer",
            "androidx.lifecycle.ProcessLifecycleInitializer", "androidx.profileinstaller.ProfileInstallerInitializer")),
            "startup initializer closure mismatch: " + initializers);
        Element receiver = only(app, "receiver");
        require(attr(receiver, "name").equals("androidx.profileinstaller.ProfileInstallReceiver") &&
                attr(receiver, "exported").equals("true") && attr(receiver, "permission").equals("android.permission.DUMP"),
                "receiver must retain its signature-level DUMP protection");
        Set<String> libraries = new HashSet<>();
        for (Element lib : children(app, "uses-library")) {
            require(attr(lib, "required").equals("false"), "optional native library became required");
            require(libraries.add(attr(lib, "name")), "duplicate optional library");
        }
        require(libraries.equals(Set.of("wear-sdk","androidx.window.extensions","androidx.window.sidecar")),
                "optional library closure mismatch: " + libraries);
        System.out.println("Verified merged fixture package, ABI-independent permissions, protected components, startup initializers and optional libraries");
    }
}
