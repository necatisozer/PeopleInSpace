// JVM side of the shared code (what the KMP jvmMain source set was): the native libraries for
// each desktop OS/CPU under src/main/resources/<os>-<arch> (built by ffi/build.sh),
// JNA, and the JVM Koin setup. Used by mcp-server and backend.
plugins {
    alias(libs.plugins.kotlinJvm)
}

java {
    toolchain {
        languageVersion = JavaLanguageVersion.of(17)
    }
}

dependencies {
    api(projects.commonKotlin)
    api(libs.jna)
}

dependencies {
    testImplementation(kotlin("test"))
    testImplementation(libs.kotlinx.coroutines.test)
}

tasks.test {
    useJUnitPlatform()
}
