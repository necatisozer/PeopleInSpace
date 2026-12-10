// Kotlin side of the shared code, for Android and the JVM alike: the UniFFI bindings to the
// Rust `common` crate (generated into src/main/kotlin/uniffi by ffi/build.sh), the OkHttp
// transport, Flow wrappers and the Koin module. This is what the KMP commonMain used to expose.
plugins {
    alias(libs.plugins.kotlinJvm)
}

java {
    toolchain {
        languageVersion = JavaLanguageVersion.of(17)
    }
}

dependencies {
    // The bindings call the native library through JNA. Android needs the AAR (it carries
    // libjnidispatch.so) and the JVM the JAR, so each platform module adds its own.
    compileOnly(libs.jna)
    api(libs.kotlinx.coroutines)
    api(libs.koin.core)
    implementation(libs.okhttp)
}
