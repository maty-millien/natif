plugins {
    id("com.android.application") version "9.5.3"
    kotlin("plugin.compose") version "2.5.0"
    kotlin("plugin.serialization") version "2.5.0"
    {{plugins}}
}

android {
    namespace = {{id}}
    compileSdk { version = release(37) { minorApiLevel = 1 } }
    ndkVersion = {{ndk}}
    defaultConfig {
        minSdk = 29
        targetSdk = 37
        versionCode = {{build}}
        versionName = {{version}}
        ndk.abiFilters += listOf("arm64-v8a", "x86_64")
    }
    signingConfigs {
        create("release") {
            System.getenv("NATIF_ANDROID_KEYSTORE")?.let { storeFile = file(it) }
            storePassword = System.getenv("NATIF_ANDROID_KEYSTORE_PASSWORD")
            keyAlias = System.getenv("NATIF_ANDROID_KEY_ALIAS")
            keyPassword = System.getenv("NATIF_ANDROID_KEY_PASSWORD") ?: storePassword
        }
    }
    buildTypes {
        debug { manifestPlaceholders["cleartext"] = "true" }
        release {
            manifestPlaceholders["cleartext"] = "false"
            isMinifyEnabled = true
            isShrinkResources = true
            proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"), "rules.pro")
            ndk.debugSymbolLevel = "FULL"
            {{signing}}
        }
    }
    sourceSets["main"].apply {
        manifest.srcFile("AndroidManifest.xml")
        kotlin.srcDir("kotlin")
        jniLibs.srcDir("jni")
        res.srcDir("res")
    }
}

androidComponents.onVariants { variant ->
    {{manifests}}
}

dependencies {
    implementation(platform("androidx.compose:compose-bom:2026.12.00"))
    implementation("androidx.compose.material3:material3")
    implementation("androidx.compose.material3:material3-adaptive-navigation-suite")
    implementation("androidx.activity:activity-compose:1.13.1")
    implementation("androidx.navigation3:navigation3-ui:1.2.2")
    implementation("io.coil-kt.coil3:coil-compose:3.7.0")
    implementation("io.coil-kt.coil3:coil-network-okhttp:3.7.0")
    implementation("org.jetbrains.kotlinx:kotlinx-serialization-json:1.13.0")
    {{libraries}}
}
