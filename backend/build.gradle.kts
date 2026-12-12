plugins {
    alias(libs.plugins.kotlinJvm)
    kotlin("plugin.serialization")
    alias(libs.plugins.shadowPlugin)
    application
}

kotlin {
    compilerOptions {
        jvmTarget.set(org.jetbrains.kotlin.gradle.dsl.JvmTarget.JVM_21)
    }
}

java {
    sourceCompatibility = JavaVersion.VERSION_21
    targetCompatibility = JavaVersion.VERSION_21
}

application {
    mainClass.set("ServerKt")
}

dependencies {
    implementation(libs.kotlinx.coroutines)
    implementation(libs.kotlinx.serialization.core)

    implementation("io.ktor:ktor-server-core:3.6.1")
    implementation("io.ktor:ktor-server-netty:3.6.1")
    implementation("io.ktor:ktor-server-cors:3.6.1")
    implementation("io.ktor:ktor-serialization-kotlinx-json:3.6.1")
    implementation("io.ktor:ktor-server-content-negotiation:3.6.1")

    implementation("io.ktor:ktor-server-swagger:3.6.1")
    implementation("io.ktor:ktor-server-routing-openapi:3.6.1")

    implementation("ch.qos.logback:logback-classic:1.6.6")

    implementation(libs.ktor.client.java)
    implementation(libs.ktor.client.content.negotiation)

    // The live ISS position comes from the shared Rust code, as it came from :common before.
    implementation(projects.commonJvm)

    testImplementation(kotlin("test"))
    testImplementation(libs.kotlinx.coroutines.test)
    testImplementation(libs.ktor.client.mock)
}

tasks.named<com.github.jengelman.gradle.plugins.shadow.tasks.ShadowJar>("shadowJar") {
    manifest {
        attributes["Main-Class"] = "ServerKt"
    }
}
