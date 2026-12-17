pluginManagement {
    repositories {
        google()
        mavenCentral()
        gradlePluginPortal()
    }
}
dependencyResolutionManagement {
    repositories {
        google()
        mavenCentral()
    }
}

rootProject.name = "nayr-android"
include(":app")
include(":ui")
// The Kotlin SDK binding lives in the repository root, not inside the app.
include(":nayr-sdk")
project(":nayr-sdk").projectDir = file("../../bindings/kotlin")
