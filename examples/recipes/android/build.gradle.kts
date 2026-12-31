plugins {
    id("com.android.application") version "9.5.3"
    kotlin("plugin.compose") version "2.5.0"
}

android {
    namespace = "dev.kit.recipes"
    compileSdk { version = release(37) { minorApiLevel = 1 } }
    defaultConfig {
        minSdk = 29
        targetSdk = 37
    }
    sourceSets["main"].apply {
        manifest.srcFile("AndroidManifest.xml")
        kotlin.srcDir("../../../crates/kit-android/kotlin")
        jniLibs.srcDir("../../../target/android/jni")
    }
}

dependencies {
    implementation(platform("androidx.compose:compose-bom:2026.12.00"))
    implementation("androidx.compose.material3:material3")
    implementation("androidx.activity:activity-compose:1.13.1")
}
