import java.io.*;
import java.nio.file.*;
import java.security.*;
import java.util.*;
import java.util.zip.*;

/** Diagnostic compile classpath only. All admitted AAR/JAR files remain
 * byte-identical in the real standard AGP packaging input. */
public final class GradleProviderClasspath {
    private static void require(boolean condition, String why) {
        if (!condition) throw new IllegalStateException(why);
    }
    private static String sha(Path file) throws Exception {
        var md = MessageDigest.getInstance("SHA-256");
        try (var in = Files.newInputStream(file)) {
            byte[] bytes = new byte[65536]; int n;
            while ((n = in.read(bytes)) >= 0) if (n > 0) md.update(bytes, 0, n);
        }
        return HexFormat.of().formatHex(md.digest());
    }
    private static void stage(Path jar, Path out) throws Exception {
        // Validate ZIP and reject duplicate member names. This is only
        // compiler input, never a substituted SDK archive.
        try (var zip = new ZipFile(jar.toFile())) {
            var names = new HashSet<String>();
            for (var entries = zip.entries(); entries.hasMoreElements(); )
                require(names.add(entries.nextElement().getName()), "duplicate jar member");
        }
        Path dest = out.resolve(sha(jar) + ".jar");
        if (Files.exists(dest)) {
            require(Files.mismatch(jar, dest) == -1, "ambiguous jar bytes");
        } else Files.copy(jar, dest);
    }
    public static void main(String[] args) throws Exception {
        require(args.length == 3, "SDK root, compile directory, Kotlin stdlib path");
        Path root = Path.of(args[0]).toRealPath(), out = Path.of(args[1]).toRealPath(), stdlib = Path.of(args[2]).toRealPath();
        var rows = Files.readAllLines(root.resolve("artifacts.tsv"));
        var identities = new HashSet<String>();
        var files = new HashSet<Path>();
        boolean hasStdlib = false;
        for (String row : rows) {
            var fields = row.split("\t",-1);
            require(fields.length == 3 && identities.add(fields[0]) &&
                fields[1].matches("[a-f0-9]{64}") &&
                Set.of("jar","aar").contains(fields[2]), "invalid or duplicate SDK row");
            Path archive = root.resolve("artifacts").resolve(fields[1] + "." + fields[2]);
            require(files.add(archive) && Files.isRegularFile(archive, LinkOption.NOFOLLOW_LINKS)
                && sha(archive).equals(fields[1]), "missing or mismatched admitted SDK archive");
            if (fields[0].startsWith("org.jetbrains.kotlin:kotlin-stdlib:")) {
                require(!hasStdlib && fields[2].equals("jar") &&
                        Files.mismatch(archive, stdlib) == -1, "stdlib must match admitted closure");
                hasStdlib = true; continue;
            }
            if (fields[2].equals("jar")) { stage(archive,out); continue; }
            try (var zip = new ZipFile(archive.toFile())) {
                var names = new HashSet<String>();
                for (var it = zip.entries(); it.hasMoreElements();) {
                    var entry=it.nextElement();
                    require(names.add(entry.getName()), "duplicate AAR member");
                    if (!entry.getName().equals("classes.jar") &&
                        !entry.getName().matches("libs/[a-zA-Z0-9_.-]+\\.jar")) continue;
                    require(!entry.isDirectory() && entry.getSize() >= 0 &&
                        entry.getSize() <= 64L*1024*1024, "invalid nested compiler jar");
                    Path temp = Files.createTempFile(out,"compiler-",".jar");
                    try (var in = zip.getInputStream(entry)) {
                        Files.copy(in,temp,StandardCopyOption.REPLACE_EXISTING);
                        require(Files.size(temp) == entry.getSize(), "truncated nested jar");
                        stage(temp,out);
                    } finally { Files.deleteIfExists(temp); }
                }
            }
        }
        require(hasStdlib && !files.isEmpty(), "admitted SDK closure lacks Kotlin runtime");
        try (var actual=Files.list(root.resolve("artifacts"))) {
            require(Set.copyOf(actual.toList()).equals(files), "unexpected SDK artifacts");
        }
        System.out.println("Verified " + files.size() + " untouched SDK artifacts; generated compiler-only classpath");
    }
}
