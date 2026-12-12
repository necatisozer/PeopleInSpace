// Microbenchmarks for the cost of calling the Rust core from Kotlin (UniFFI over JNA), against
// the plain Kotlin code the KMP version ran. Run on a physical device:
//   ./gradlew :benchmark:connectedReleaseAndroidTest
plugins {
    id("com.android.library")
    id("androidx.benchmark") version "1.5.0"
}

android {
    namespace = "dev.johnoreilly.benchmark"
    compileSdk = libs.versions.compileSdk.get().toInt()
    defaultConfig {
        minSdk = libs.versions.minSdk.get().toInt()
        testInstrumentationRunner = "androidx.benchmark.junit4.AndroidBenchmarkRunner"
    }
    testBuildType = "release"
    buildTypes {
        release {
            isDefault = true
        }
    }
}

dependencies {
    androidTestImplementation(projects.commonAndroid)
    androidTestImplementation(libs.kotlinx.coroutines)
    androidTestImplementation("${libs.jna.get()}@aar")
    androidTestImplementation("androidx.benchmark:benchmark-junit4:1.5.0")
}
