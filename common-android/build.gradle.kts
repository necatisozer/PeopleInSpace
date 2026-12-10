// Android side of the shared code (what the KMP androidMain source set was): the Rust library
// for each Android ABI under src/main/jniLibs (built by ffi/build.sh), JNA, the view
// models, the Android Koin setup and the ISS map composable.
plugins {
    id("com.android.library")
    alias(libs.plugins.compose.compiler)
}

android {
    namespace = "dev.johnoreilly.common"
    compileSdk = libs.versions.compileSdk.get().toInt()
    defaultConfig {
        minSdk = libs.versions.minSdk.get().toInt()
        consumerProguardFiles("consumer-rules.pro")
    }
    buildFeatures {
        compose = true
    }
}

dependencies {
    api(projects.commonKotlin)
    // UniFFI's Kotlin bindings call into the .so through JNA; the AAR carries libjnidispatch.so.
    implementation("${libs.jna.get()}@aar")

    api(libs.androidx.lifecycle.viewmodel.ktx)
    implementation(libs.androidx.lifecycle.compose)
    api(libs.koin.android)

    implementation(platform(libs.androidx.compose.bom))
    implementation(libs.androidx.compose.foundation)
    implementation(libs.androidx.compose.material3)
    implementation(libs.androidx.compose.runtime)
    implementation(libs.androidx.compose.ui)
    implementation(libs.osmdroidAndroid)
    implementation(libs.osm.android.compose)
}
