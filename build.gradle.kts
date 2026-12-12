plugins {
    alias(libs.plugins.android.application) apply false
    alias(libs.plugins.kotlinJvm) apply false
    alias(libs.plugins.kotlinx.serialization) apply false
    alias(libs.plugins.gradleVersionsPlugin) apply false
    alias(libs.plugins.shadowPlugin) apply false
    alias(libs.plugins.compose.compiler) apply false
}

val kotlinVersion = libs.versions.kotlin.get()
allprojects {
    configurations.all {
        resolutionStrategy {
            force("org.jetbrains.kotlin:kotlin-test:$kotlinVersion")
            force("org.jetbrains.kotlin:kotlin-test-common:$kotlinVersion")
            force("org.jetbrains.kotlin:kotlin-test-annotations-common:$kotlinVersion")
        }
    }
}
