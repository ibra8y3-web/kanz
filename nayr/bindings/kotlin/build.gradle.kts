plugins {
    kotlin("jvm") version "1.9.22"
    application
}

repositories { mavenCentral() }

kotlin { jvmToolchain(17) }

// This module lives inside the Rust repository: the engine is built by cargo,
// the Kotlin wrapper only calls into it.
val repoRoot: File = file("../..").canonicalFile

application { mainClass.set("nayr.sdk.BindingTestKt") }

tasks.register<Exec>("nativeHostLib") {
    workingDir = repoRoot
    commandLine("bash", "-lc", "PATH=/home/sandbox/.cargo/bin:\$PATH cargo build --release -p nayr-jni")
}

tasks.named<JavaExec>("run") {
    dependsOn("nativeHostLib")
    workingDir = repoRoot
    jvmArgs("-Djava.library.path=${repoRoot}/target/release")
    args("${repoRoot}/bindings/vectors/roundtrip-vectors.tsv")
}
