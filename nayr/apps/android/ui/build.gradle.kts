plugins {
    id("com.android.library")
    kotlin("android")
    id("app.cash.paparazzi")
}

android {
    namespace = "com.nayr.ui"
    compileSdk = 33
    defaultConfig { minSdk = 30 }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
    kotlinOptions { jvmTarget = "17" }
    sourceSets["main"].kotlin.srcDir("src/main/kotlin")
    testOptions { unitTests.isIncludeAndroidResources = true }
}

dependencies {
    implementation(project(":nayr-sdk"))
    implementation("androidx.core:core:1.10.1")
    testImplementation("junit:junit:4.13.2")
    testImplementation(project(":nayr-sdk"))
}

// The screenshot tests call the real engine, so the JNI library must be loadable.
val repoRoot: File = file("../../..").canonicalFile
tasks.withType<Test>().configureEach {
    systemProperty("java.library.path", "${repoRoot}/target/release")
}
