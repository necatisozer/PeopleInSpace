//! Builds `common` into the native library the other languages load. The KMP `ios-export`
//! module did this for Swift only, because Android and the JVM linked the Kotlin `common`
//! directly; with a Rust core every non-Rust platform needs the exported library.

common::uniffi_reexport_scaffolding!();
