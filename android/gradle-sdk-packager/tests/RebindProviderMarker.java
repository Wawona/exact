import java.io.*;
import java.nio.file.*;
import java.security.*;
import java.util.*;
import java.util.zip.*;

/** Package only the actual recompiled canonical marker class. All other
 * app-owned provider entries must retain byte-identical class/metadata
 * payloads; raw SDK AAR/JAR files and the real host jar are not touched. */
public final class RebindProviderMarker {
    private static void check(boolean b,String why) { if(!b) throw new IllegalStateException(why); }
    private static String marker(Path modules, Path resources) throws Exception {
        MessageDigest md=MessageDigest.getInstance("SHA-256");
        md.update(Files.readAllBytes(modules)); md.update((byte)0);
        md.update(Files.readAllBytes(resources));
        return "exact/android/app/ExactModuleRelease_"+HexFormat.of().formatHex(md.digest())+".class";
    }
    private static Map<String,byte[]> read(Path jar) throws Exception {
        Map<String,byte[]> result=new LinkedHashMap<>();
        try(var z=new ZipFile(jar.toFile())) {
            for(var it=z.entries();it.hasMoreElements();) {
                var e=it.nextElement();
                check(!result.containsKey(e.getName()), "duplicate provider jar entry");
                check(e.getSize()>=0 && e.getSize()<=32L*1024*1024,"invalid provider entry size");
                try(var in=z.getInputStream(e)){result.put(e.getName(),in.readAllBytes());}
            }
        }
        return result;
    }
    public static void main(String[] args)throws Exception {
        check(args.length==6,"old.jar modules.json old-resources.json new-resources.json marker-classes new.jar");
        Path oldJar=Path.of(args[0]), modules=Path.of(args[1]), oldRes=Path.of(args[2]), newRes=Path.of(args[3]);
        Path classes=Path.of(args[4]), out=Path.of(args[5]);
        String oldMarker=marker(modules,oldRes),newMarker=marker(modules,newRes);
        check(!oldMarker.equals(newMarker),"resource binding did not change");
        check(!Files.exists(out),"fresh provider jar required");
        var unchanged=read(oldJar);
        var markers=unchanged.keySet().stream().filter(n->n.startsWith("exact/android/app/ExactModuleRelease_")&&n.endsWith(".class")).toList();
        check(markers.equals(List.of(oldMarker)),"old provider release marker mismatch");
        Path actual=classes.resolve(newMarker);
        check(Files.isRegularFile(actual,LinkOption.NOFOLLOW_LINKS),"missing actual compiled replacement marker");
        try(var walk=Files.walk(classes)) {
            var compiled=walk.filter(Files::isRegularFile).filter(p->p.toString().endsWith(".class")).toList();
            check(compiled.equals(List.of(actual)),"marker compilation created unexpected classes");
        }
        byte[] next=Files.readAllBytes(actual);
        check(next.length>=10 && next[0]==(byte)0xca && next[1]==(byte)0xfe &&
            next[2]==(byte)0xba && next[3]==(byte)0xbe,"replacement is not actual JVM class");
        unchanged.remove(oldMarker);
        Path tmp=Files.createTempFile(out.toAbsolutePath().getParent(),"rebound-provider-",".jar");
        try {
            try(var zip=new ZipOutputStream(Files.newOutputStream(tmp))) {
                for(var e:unchanged.entrySet()){
                    var entry=new ZipEntry(e.getKey());
                    entry.setTime(0L);
                    zip.putNextEntry(entry);zip.write(e.getValue());zip.closeEntry();
                }
                var entry=new ZipEntry(newMarker);entry.setTime(0L);
                zip.putNextEntry(entry);zip.write(next);zip.closeEntry();
            }
            var actualJar=read(tmp);
            check(Arrays.equals(actualJar.remove(newMarker),next),"new marker bytes mismatch");
            check(actualJar.keySet().equals(unchanged.keySet()),"provider membership changed");
            for(var e:unchanged.entrySet())check(Arrays.equals(actualJar.get(e.getKey()),e.getValue()),"unchanged provider payload differs "+e.getKey());
            Files.move(tmp,out,StandardCopyOption.ATOMIC_MOVE);
            System.out.println("Retained "+unchanged.size()+" actual provider entries byte-identically; compiled marker replaced: "+newMarker);
        } finally {Files.deleteIfExists(tmp);}
    }
}
