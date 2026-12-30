import java.io.IOException
import java.util.zip.ZipFile
import java.nio.file.Files
import java.security.MessageDigest
import java.util.Properties
import groovy.json.JsonSlurper

plugins { id("com.android.application") version "9.1.0" }

// This build accepts an already admitted, resolved SDK file closure. It does not
// resolve arbitrary app library coordinates, rewrite AARs or discard contributions.
val inputRoot = file(providers.gradleProperty("exactSdkInput").get()).canonicalFile
require(inputRoot.isDirectory) { "exactSdkInput must be a prepared input directory" }
fun input(name: String) = inputRoot.resolve(name)
val properties = Properties().apply { input("app.properties").inputStream().use { load(it) } }
val appId = properties.getProperty("applicationId")
require(appId.matches(Regex("[A-Za-z][A-Za-z0-9_]*(\\.[A-Za-z][A-Za-z0-9_]*)+")))
val min = properties.getProperty("minSdk").toInt()
val target = properties.getProperty("targetSdk").toInt()
require(min in 29..36 && target in min..36)
val abi = properties.getProperty("abi")
require(abi in setOf("arm64-v8a", "x86_64")) { "Explicit single ABI is required" }

fun sha(file: File): String {
    val md = MessageDigest.getInstance("SHA-256")
    file.inputStream().buffered().use { stream ->
        val bytes = ByteArray(64 * 1024)
        while (true) {
            val n = stream.read(bytes)
            if (n < 0) break
            md.update(bytes, 0, n)
        }
    }
    return md.digest().joinToString("") { "%02x".format(it) }
}

val artifactRows = input("artifacts.tsv").readLines().map { line ->
    val parts = line.split('\t')
    require(parts.size == 3 && parts[0].isNotBlank() &&
        parts[1].matches(Regex("[0-9a-f]{64}")) && parts[2] in setOf("jar", "aar"))
    Triple(parts[0], parts[1], parts[2])
}
require(artifactRows.isNotEmpty())
require(artifactRows.map { it.first }.distinct().size == artifactRows.size) { "Duplicate module identity" }
require(artifactRows.map { it.second to it.third }.distinct().size == artifactRows.size) { "Duplicate artifact bytes" }
val artifacts = artifactRows.map { (_, digest, ext) ->
    val file = input("artifacts/$digest.$ext")
    require(file.isFile && !Files.isSymbolicLink(file.toPath()) && sha(file) == digest) {
        "Missing or mismatched admitted SDK artifact: $digest.$ext"
    }
    file
}
require(input("artifacts").listFiles()?.sortedBy { it.name } == artifacts.sortedBy { it.name }) {
    "Unexpected SDK artifacts outside the admitted closure"
}

// Optional canonical host export is separate from the SDK dependency
// closure. Bind all actual output bytes before allowing AGP consumption.
val hostRoot = providers.gradleProperty("exactHostInput").orNull?.let { file(it).canonicalFile }
val hostJars = hostRoot?.let { host ->
    require(host.isDirectory && abi == "x86_64")
    require(host.resolve("UNPACKAGED-HOST").readText().contains("package=not-run; runtime=not-run"))
    require(host.resolve("required-sdk-artifacts.tsv").readBytes().contentEquals(input("artifacts.tsv").readBytes()))
    val rows = host.resolve("sha256.txt").readLines().associate { line ->
        val match = Regex("([a-f0-9]{64})  \\./([a-zA-Z0-9_./-]+)").matchEntire(line)
            ?: error("Invalid host receipt row")
        val path = match.groupValues[2]
        require(path.split('/').all { it.isNotEmpty() && it != "." && it != ".." })
        path to match.groupValues[1]
    }
    require(rows.size == host.resolve("sha256.txt").readLines().size)
    val actual = host.walkTopDown().filter { it.isFile && it != host.resolve("sha256.txt") }
        .map { it.relativeTo(host).invariantSeparatorsPath }.toSet()
    require(actual == rows.keys)
    for ((path, digest) in rows) {
        val file = host.resolve(path)
        require(file.isFile && !Files.isSymbolicLink(file.toPath()) && sha(file) == digest) {
            "Canonical host output mismatch: $path"
        }
    }
    require(setOf("app-classes.jar", "app-modules.jar", "assets/app.plan",
        "assets/ExactModules.json", "assets/ExactResources.json",
        "lib/$abi/libexact_android.so").all { it in rows })
    val identityFile = host.resolve("ExactHostIdentity.json")
    if (!identityFile.exists()) {
        // Historical paired reference receipt only. Generic products must
        // bring a complete immutable host identity, not override package ID.
        require(appId == "dev.exact.wearmaterialreference") { "reference-only host receipt cannot admit another product" }
    } else {
        require(appId != "dev.exact.wearmaterialreference")
        val identity = JsonSlurper().parse(identityFile) as Map<*, *>
        val manifestInput = input("app.json")
        require(manifestInput.isFile && !Files.isSymbolicLink(manifestInput.toPath()))
        val manifest = JsonSlurper().parse(manifestInput) as Map<*, *>
        val contractApp = manifest["app"] as Map<*, *>
        val androidHost = (manifest["host"] as Map<*, *>)["android"] as Map<*, *>
        val effective = androidHost["applicationId"] ?: (contractApp["id"] as String).replace('-', '_')
        require(identity["format"] == 1 && identity["wear"] == true && androidHost["wear"] == true)
        require(identity["contractAppId"] == contractApp["id"] && identity["applicationId"] == appId && effective == appId)
        require(identity["abi"] == abi && identity["minSdk"] == min && identity["targetSdk"] == target)
        require(identity["manifestSha256"] == sha(manifestInput))
        require(identity["stockFactory"] == "exact.wear.material3.ExactWearStockRendererFactoryImpl")
        require(identity["planSha256"] == rows["assets/app.plan"] && identity["modulesSha256"] == rows["assets/ExactModules.json"] &&
            identity["resourcesSha256"] == rows["assets/ExactResources.json"] &&
            identity["sdkClosureSha256"] == rows["required-sdk-artifacts.tsv"] &&
            identity["sdkNativeSha256"] == rows["sdk-native-libs.tsv"])
        require(host.resolve("host-stock-sdk.json").readBytes().contentEquals(input("host-stock-sdk.json").readBytes()))
        val stock = JsonSlurper().parse(host.resolve("host-stock-sdk.json")) as Map<*, *>
        require(stock["format"] == 1 && stock["capability"] == "wear-material3" && stock["factory"] == identity["stockFactory"] &&
            stock["closureSha256"] == identity["sdkClosureSha256"])
        require(artifactRows.any { it.second == stock["sdkArtifactSha256"] && it.third == "aar" })
    }
    listOf(host.resolve("app-classes.jar"), host.resolve("app-modules.jar"))
} ?: emptyList()

android {
    // Packaging consumes already compiled Kotlin/JVM artifacts and the one
    // admitted stdlib. Avoid AGP injecting its unrelated default KGP/runtime.
    // https://developer.android.com/build/migrate-to-built-in-kotlin
    enableKotlin = false
    namespace = appId
    compileSdk = 36
    defaultConfig {
        applicationId = appId
        minSdk = min
        targetSdk = target
        versionCode = 1
        versionName = "1"
        ndk { abiFilters += abi }
    }
    sourceSets.getByName("main") {
        manifest.srcFile(input("AndroidManifest.xml"))
        java.srcDir(input("java"))
        assets.srcDir(input("assets"))
        jniLibs.srcDir(input("jniLibs"))
        hostRoot?.let { host ->
            assets.srcDir(host.resolve("assets"))
            jniLibs.srcDir(host.resolve("lib"))
        }
    }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
        isCoreLibraryDesugaringEnabled = true
    }
    buildTypes.getByName("release") {
        isMinifyEnabled = true
        isShrinkResources = false
        proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"), input("proguard-rules.pro"))
    }
    androidResources.noCompress += listOf("plan", "ibc", "bin", "exls", "json", "name", "shaders", "assets")
    if (hostRoot != null) {
        androidResources.noCompress += "dex"
        // Keep every bound application asset byte-identical. Preserve the
        // existing reference path and admit all explicit source extensions.
        if (hostRoot.resolve("ExactHostIdentity.json").isFile) {
            val exts = hostRoot.resolve("assets").walkTopDown().filter { it.isFile }.map { it.extension }.toSet()
            require(exts.none { it.isEmpty() })
            androidResources.noCompress += exts
        }
    }
    packaging {
        jniLibs.useLegacyPackaging = false
        // The already-linked Exact native artifact must remain byte-identical.
        if (hostRoot != null) jniLibs.keepDebugSymbols += "**/libexact_android.so"
        // Preserve license/notice contributions if multiple libraries carry one path.
        resources.merges += setOf("META-INF/AL2.0", "META-INF/LGPL2.1", "META-INF/LICENSE*", "META-INF/NOTICE*")
    }
}
dependencyLocking { lockAllConfigurations() }
dependencies {
    implementation(files(artifacts))
    if (hostJars.isNotEmpty()) implementation(files(hostJars))
    coreLibraryDesugaring("com.android.tools:desugar_jdk_libs:2.1.5")
}

// Resolve the actual AGP resource-link task output, not internal directory
// naming conventions (which changed between AGP versions).
tasks.register("exactProcessedResourceArchive") {
    dependsOn("processReleaseResources")
    val result = layout.buildDirectory.file("exact-resource-binding/processed-resources.ap_")
    outputs.file(result)
    outputs.upToDateWhen { false }
    doLast {
        val linkTask = tasks.getByName("processReleaseResources")
        val files = linkTask.outputs.files.files.flatMap { path ->
            if (path.isDirectory) path.walkTopDown().filter { it.isFile }.toList()
            else listOf(path)
        }.distinctBy { it.canonicalFile }
        val archives = files.filter { file ->
            try {
                ZipFile(file).use { zip ->
                    val names = zip.entries().asSequence().map { it.name }.toList()
                    names.size == names.distinct().size &&
                        "AndroidManifest.xml" in names && "resources.arsc" in names &&
                        names.all { it == "AndroidManifest.xml" || it == "resources.arsc" || it.startsWith("res/") }
                }
            } catch (_: java.io.IOException) { false }
        }
        require(archives.size == 1) {
            "Expected one genuine AGP processed resource archive; found ${archives.size}; outputs=${files.map { it.relativeTo(projectDir) }}"
        }
        val target = result.get().asFile
        target.parentFile.mkdirs()
        archives.single().copyTo(target, overwrite = true)
        println("exactProcessedResourceArchive=${target.relativeTo(projectDir)} sha256=${sha(target)}")
    }
}
