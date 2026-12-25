import java.util.Properties

plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
    id("org.jetbrains.kotlin.plugin.compose")
}

// The signing key is never in the repository. scripts/create-signing-key.sh
// makes it, and scripts/make-android-kit.sh asks for its password.
val signing = Properties().apply {
    val file = rootProject.file("signing/signing.properties")
    if (file.exists()) file.inputStream().use(::load)
}
val signingPassword: String? = System.getenv("FLARE_SIGNING_PASSWORD")

android {
    namespace = "com.flare.mesh"
    compileSdk = 35
    buildToolsVersion = "35.0.0"
    ndkVersion = "27.1.12297006"

    defaultConfig {
        applicationId = "com.flare.mesh"
        minSdk = 26
        targetSdk = 35
        versionCode = 20
        versionName = "2.0.0"
        // The processors that the Rust core is built for. Some libraries bring
        // more, and then Flare could be installed on a phone where it cannot run.
        ndk.abiFilters += setOf("arm64-v8a", "armeabi-v7a", "x86_64")
        // The languages of Flare, as in res/xml/languages.xml ("iw" is Hebrew).
        resourceConfigurations += setOf("en", "iw", "ar", "fa", "es", "ru", "zh-rCN", "ko")
    }

    signingConfigs {
        if (!signing.isEmpty && signingPassword != null) {
            create("release") {
                storeFile = rootProject.file("signing/${signing.getProperty("storeFile")}")
                keyAlias = signing.getProperty("keyAlias")
                storePassword = signingPassword
                keyPassword = signingPassword
            }
        }
    }

    buildTypes {
        release {
            isMinifyEnabled = true
            isShrinkResources = true
            proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"), "proguard-rules.pro")
            // Null without the key: then Gradle makes an unsigned file, which
            // no phone accepts. A debug key must never sign a release.
            signingConfig = signingConfigs.findByName("release")
        }
        debug { applicationIdSuffix = ".debug" }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
    kotlinOptions {
        jvmTarget = "17"
        allWarningsAsErrors = true
    }
    buildFeatures {
        compose = true
        buildConfig = true
    }
    lint {
        warningsAsErrors = true
        // New library versions are a decision, not an error.
        disable += setOf("GradleDependency", "AndroidGradlePluginVersion", "OldTargetApi")
        // The numbers in these texts are fixed limits, such as "at least 8 characters".
        disable += "PluralsCandidate"
    }
    // Do not put a list of the libraries, readable only by Google, into the app.
    dependenciesInfo {
        includeInApk = false
        includeInBundle = false
    }
    packaging.resources.excludes += setOf("META-INF/*.version", "META-INF/**/LICENSE*", "DebugProbesKt.bin")
}

dependencies {
    implementation(platform("androidx.compose:compose-bom:2024.12.01"))
    implementation("androidx.compose.ui:ui")
    implementation("androidx.compose.material3:material3")
    implementation("androidx.compose.material:material-icons-extended")
    implementation("androidx.activity:activity-compose:1.9.3")
    implementation("androidx.navigation:navigation-compose:2.8.5")
    implementation("androidx.lifecycle:lifecycle-runtime-compose:2.8.7")
    implementation("androidx.appcompat:appcompat:1.7.0")
    implementation("androidx.core:core-ktx:1.15.0")
    implementation("org.jetbrains.kotlinx:kotlinx-coroutines-android:1.9.0")
    implementation("androidx.biometric:biometric:1.1.0")
    implementation("com.jakewharton.timber:timber:5.0.1")
    // Makes and reads QR codes on the phone, without a Google service.
    implementation("com.journeyapps:zxing-android-embedded:4.3.0")
    // Connects Kotlin to the Rust core.
    implementation("net.java.dev.jna:jna:5.14.0@aar")
}
