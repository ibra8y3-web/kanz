plugins {
    id("com.android.application")
    kotlin("android")
}

val repoRoot: File = file("../../..").canonicalFile

android {
    namespace = "com.nayr.app"
    compileSdk = 33

    defaultConfig {
        applicationId = "com.nayr.app"
        minSdk = 30
        targetSdk = 33
        versionCode = 11
        versionName = "2.0.8"
        ndk { abiFilters += listOf("arm64-v8a") }
    }

    signingConfigs {
        create("release") {
            storeFile = file("../nayr-release.jks")
            storePassword = "nayr-release"
            keyAlias = "nayr"
            keyPassword = "nayr-release"
        }
    }

    buildTypes {
        release {
            isMinifyEnabled = false
            signingConfig = signingConfigs.getByName("release")
        }
        debug {
            signingConfig = signingConfigs.getByName("release")
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }

    kotlinOptions { jvmTarget = "17" }

    sourceSets["main"].kotlin.srcDir("src/main/kotlin")
}

dependencies {
    implementation(project(":nayr-sdk"))
    implementation(project(":ui"))
    implementation("androidx.core:core:1.10.1")
    implementation("androidx.activity:activity-ktx:1.7.2")
    val cameraX = "1.2.3"
    implementation("androidx.camera:camera-core:$cameraX")
    implementation("androidx.camera:camera-camera2:$cameraX")
    implementation("androidx.camera:camera-lifecycle:$cameraX")
    implementation("androidx.camera:camera-view:$cameraX")
}

// The native engine for the phone: built by cargo with the NDK linker, then
// dropped into jniLibs so it ships inside the APK.
val buildNative by tasks.registering(Exec::class) {
    workingDir = repoRoot
    commandLine(
        "bash", "-lc",
        "PATH=/home/sandbox/.cargo/bin:\$PATH cargo build --release -p nayr-jni --target aarch64-linux-android && " +
            "mkdir -p apps/android/app/src/main/jniLibs/arm64-v8a && " +
            "cp target/aarch64-linux-android/release/libnayr_jni.so apps/android/app/src/main/jniLibs/arm64-v8a/libnayr_jni.so",
    )
}

tasks.named("preBuild") { dependsOn(buildNative) }
