import java.security.MessageDigest
import org.jetbrains.kotlin.gradle.dsl.JvmTarget

plugins {
    id("com.android.library") version "9.1.0"
    id("org.jetbrains.kotlin.plugin.compose") version "2.3.20"
}

android {
    namespace = "exact.wear.material3"
    compileSdk = 36
    defaultConfig { minSdk = 29 }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
    buildFeatures { compose = true }
}

kotlin {
    compilerOptions { jvmTarget.set(JvmTarget.JVM_17) }
}

dependencyLocking { lockAllConfigurations() }

dependencies {
    implementation(platform("androidx.compose:compose-bom:2026.03.01"))
    implementation("androidx.wear.compose:compose-material3:1.6.0")
    implementation("androidx.wear.compose:compose-foundation:1.6.0")
    implementation("androidx.activity:activity-compose:1.13.0")
}

// Resolve the same release runtime that Exact's locked SDK staging will consume.
tasks.register("exactMaterialRuntimeAudit") {
    dependsOn("bundleReleaseAar")
    doLast {
        val output = layout.buildDirectory.file("wear-runtime.tsv").get().asFile
        output.parentFile.mkdirs()
        val files = configurations.getByName("releaseRuntimeClasspath").incoming.artifacts.artifacts
        output.writeText(files.sortedBy { it.id.componentIdentifier.displayName }.joinToString("\n") {
            val digest = MessageDigest.getInstance("SHA-256").digest(it.file.readBytes())
                .joinToString("") { byte -> "%02x".format(byte) }
            listOf(it.id.componentIdentifier.displayName, it.file.name, digest).joinToString("\t")
        } + "\n")
    }
}
