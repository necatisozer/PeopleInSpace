package dev.johnoreilly.common.remote

// The models are generated from the Rust records; these aliases keep the app's imports unchanged.
public typealias Assignment = uniffi.peopleinspace.Assignment
public typealias IssPosition = uniffi.peopleinspace.IssPosition
public typealias OrbitPoint = uniffi.peopleinspace.OrbitPoint

/** The Kotlin class defaulted height and velocity to NaN; UniFFI defaults cannot express NaN. */
public fun OrbitPoint(t: Long, lt: Double, ln: Double): OrbitPoint =
    OrbitPoint(t, lt, ln, Float.NaN, Float.NaN, true)
