import java.util.Properties

plugins {
    id("com.android.application")
    id("kotlin-android")
    // The Flutter Gradle Plugin must be applied after the Android and Kotlin Gradle plugins.
    id("dev.flutter.flutter-gradle-plugin")
}

// Release signing: android/key.properties is written by CI from secrets (or
// created locally, gitignored). Absent, or its keystore not on this machine
// (e.g. a Windows path when building in WSL) -> debug signing, so builds and
// `flutter run --release` still work.
val keystoreProperties = Properties().apply {
    val f = rootProject.file("key.properties")
    if (f.exists()) f.inputStream().use { load(it) }
}
// Relative paths (what CI writes) resolve against android/. Plain java.io.File, not
// rootProject.file(), which would treat "C:/..." as a URL and fail the build.
val releaseKeystore: File? = keystoreProperties.getProperty("storeFile")?.let { path ->
    File(path).takeIf { it.isAbsolute } ?: File(rootProject.projectDir, path)
}
val hasReleaseKeystore = releaseKeystore?.exists() == true

android {
    namespace = "com.death_dice"
    // Pinned to satisfy Google Play's Aug 2026 target-API requirement (API 36).
    // Overrides Flutter 3.32.8's default (35) so the level doesn't track Flutter.
    compileSdk = 36
    ndkVersion = flutter.ndkVersion

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_11
        targetCompatibility = JavaVersion.VERSION_11
    }

    kotlinOptions {
        jvmTarget = JavaVersion.VERSION_11.toString()
    }

    defaultConfig {
        // The Play package. Never change it: Play would treat a new id as a new app.
        applicationId = "com.death_dice"
        // Play's automatic protection requires API 24+; Flutter 3.32.8's
        // default (21) would block it.
        minSdk = 24
        targetSdk = 36
        versionCode = flutter.versionCode
        versionName = flutter.versionName
        resValue("string", "app_name", "Death Dice")
    }

    signingConfigs {
        if (hasReleaseKeystore) {
            create("release") {
                storeFile = releaseKeystore
                storePassword = keystoreProperties["storePassword"] as String
                keyAlias = keystoreProperties["keyAlias"] as String
                keyPassword = keystoreProperties["keyPassword"] as String
            }
        }
    }

    buildTypes {
        // Debug builds (mise run flutter:install) are a separate app, "Death Dice (dev)": they
        // install next to the Play build and only ever play on stage (lib/config/server.dart).
        debug {
            applicationIdSuffix = ".dev"
            resValue("string", "app_name", "Death Dice (dev)")
        }
        release {
            signingConfig = if (hasReleaseKeystore) {
                signingConfigs.getByName("release")
            } else {
                signingConfigs.getByName("debug")
            }
        }
    }
}

flutter {
    source = "../.."
}
