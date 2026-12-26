import java.nio.file.Path;
import java.util.ArrayList;
import java.util.regex.Pattern;
import javax.xml.parsers.DocumentBuilderFactory;
import org.w3c.dom.Element;
import org.w3c.dom.Node;

/** Fail closed if the actual native fixture content or uniquely enabled tap target is absent. */
class VerifyWearFixtureUi {
    static final String PACKAGE = "dev.exact.weargradlefixture";
    static final Pattern BOUNDS = Pattern.compile("\\[(\\d+),(\\d+)\\]\\[(\\d+),(\\d+)\\]");
    public static void main(String[] args) throws Exception {
        if (args.length != 2 || !(args[1].equals("headline") || args[1].equals("reattached"))) {
            throw new IllegalArgumentException("usage: hierarchy.xml headline|reattached");
        }
        var factory = DocumentBuilderFactory.newInstance();
        factory.setFeature("http://apache.org/xml/features/disallow-doctype-decl", true);
        var doc = factory.newDocumentBuilder().parse(Path.of(args[0]).toFile());
        var nodes = doc.getElementsByTagName("node");
        var targets = new ArrayList<Element>();
        boolean heading = false;
        boolean card = false;
        for (int i = 0; i < nodes.getLength(); i++) {
            var node = (Element) nodes.item(i);
            if (!PACKAGE.equals(node.getAttribute("package"))) continue;
            var text = node.getAttribute("text");
            heading |= text.equals(args[1].equals("headline") ?
                "Nested native SDK fixture" : "Reattached native SDK");
            card |= text.equals("Lifecycle survived");
            if (!text.equals("Continue")) continue;
            for (Node a = node; a instanceof Element e; a = a.getParentNode()) {
                if (PACKAGE.equals(e.getAttribute("package"))
                    && e.getAttribute("clickable").equals("true")
                    && e.getAttribute("enabled").equals("true")) {
                    targets.add(node); break;
                }
            }
        }
        if (!heading) throw new IllegalStateException("native fixture heading absent");
        if (args[1].equals("reattached")) {
            if (!card || !targets.isEmpty()) throw new IllegalStateException("native reattached list absent");
            System.out.println("reattached native list verified"); return;
        }
        if (targets.size() != 1) throw new IllegalStateException("unique actionable Continue absent");
        var m = BOUNDS.matcher(targets.get(0).getAttribute("bounds"));
        if (!m.matches()) throw new IllegalStateException("invalid native bounds");
        int x1 = Integer.parseInt(m.group(1)), y1 = Integer.parseInt(m.group(2));
        int x2 = Integer.parseInt(m.group(3)), y2 = Integer.parseInt(m.group(4));
        if (x2 <= x1 || y2 <= y1) throw new IllegalStateException("empty native label");
        System.out.printf("%d %d%n", (x1+x2)/2, (y1+y2)/2);
    }
}
