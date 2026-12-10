# PeopleInSpace

> **What If... Kotlin Multiplatform disappeared overnight?**
>
> This is a thought experiment in the spirit of Marvel's *What If...?*: a fork of
> [joreilly/PeopleInSpace](https://github.com/joreilly/PeopleInSpace), one of the best known
> KMP samples, migrated as if KMP and Compose Multiplatform had been shut down today and the
> team still wanted to share logic across platforms. KMP is not going anywhere; this branch only
> asks what the exit would cost.
>
> The rules of the experiment:
> * a one-to-one replacement: same modules, same features, no platform dropped (Linux included);
> * only the code-sharing layer (KMP, Compose Multiplatform) is replaced. Kotlin stays where it is
>   a single-platform language: the Android and Wear OS apps, the Ktor backend and the MCP server;
> * shared logic moves to Rust and reaches every client through UniFFI (Kotlin, Swift, C#) or
>   wasm-bindgen (web); Compose Desktop becomes egui and Compose for Web becomes HTML/TypeScript.
>
> | Before (KMP/CMP) | After (this fork) |
> | --- | --- |
> | `common` KMP module (Ktor, Koin, coroutines) | `common` Rust crate (tokio, platform HTTP transports) |
> | `db` SQLDelight module | `db` Rust crate (rusqlite, sqlite-wasm-rs on the web) |
> | `ios-export` XCFramework via Kotlin/Native | `ffi` Rust crate + `ffi/build.sh` (XCFramework, Android `.so`, JVM natives, Windows DLL) |
> | Compose Desktop | `desktop` (Rust, egui) |
> | Compose for Web (Wasm) | `web` (Rust Wasm + TypeScript) |
> | Kotlin/Native NuGet package for WinUI | C# bindings from `uniffi-bindgen-cs` |

![kotlin-version](https://img.shields.io/badge/kotlin-2.4.0-blue?logo=kotlin)

Project whose shared logic is written in **Rust** (exported through [UniFFI](https://github.com/mozilla/uniffi-rs)) with SwiftUI, Jetpack Compose, Compose for Wear OS, egui desktop, web and WinUI clients along with Ktor backend. It was a Kotlin Multiplatform project; the shared code was replaced one-to-one, keeping every client and feature. Currently running on
* Android (Jetpack Compose)
* Android App Widget (Compose based Glance API - contributed by https://github.com/yschimke)
* Wear OS (Compose for Wear OS - primarily developed by https://github.com/yschimke)  
* iOS (SwiftUI)
* Desktop: macOS, Linux and Windows (Rust + egui)
* Web (HTML/TypeScript, shared code compiled to Wasm)
* Windows (WinUI 3)
* JVM (small Ktor back end service + `Main.kt` in `common-jvm` module)
* MCP server (using the same shared code)

The people data comes from [The Space Devs API](https://thespacedevs.com/llapi) (names, bios and images of the people
currently in space) and the position of the International Space Station from the
[Where the ISS at? API](https://wheretheiss.at/w/developer), both served through this
project's own small Ktor backend (see `backend` module below).

The original project is included as sample in the official [Kotlin Multiplatform docs](https://kotlinlang.org/docs/multiplatform-samples.html) and also the [Google Dev Library](https://devlibrary.withgoogle.com/products/android)

### Architecture

All of the clients are thin UI layers over the same `common` Rust crate: a single repository that
treats the local SQLite database (`db` crate) as the source of truth, refreshes it from the network
and hands every client the same UI states (`PersonListUiState`, `IssPositionUiState`). Each platform
supplies only the HTTP transport (OkHttp, URLSession, HttpClient, fetch, reqwest); headers,
deadlines, retries and JSON decoding are shared. `ffi` builds the one native library that
Kotlin, Swift and C# load, and generates their bindings.

```mermaid
flowchart TB
    subgraph clients["Clients"]
        direction LR
        android["<b>app</b><br/>Android · Jetpack Compose<br/>+ Glance / Remote Compose widgets"]
        wear["<b>wearApp</b><br/>Wear OS · Compose + Tile"]
        ios["<b>PeopleInSpaceSwiftUI</b><br/>iOS · SwiftUI"]
        desktop["<b>desktop</b><br/>macOS · Linux · Windows · egui"]
        web["<b>web</b><br/>HTML/TypeScript + Wasm"]
        winui["<b>windows/WinUiApp</b><br/>.NET · WinUI 3"]
        mcp["<b>mcp-server</b><br/>JVM · Kotlin MCP SDK"]
    end

    subgraph bindings["Bindings (ffi, UniFFI / wasm-bindgen)"]
        direction LR
        kotlin["<b>common-kotlin</b> + common-android / common-jvm<br/>Kotlin · Flow wrappers · Koin"]
        swift["Swift<br/>XCFramework"]
        csharp["C#<br/>peopleinspace.dll"]
        wasm["Wasm<br/>web crate"]
    end

    subgraph common["common (Rust)"]
        direction TB
        repo["<b>PeopleInSpaceRepository</b><br/>offline-first: DB is source of truth,<br/>ISS position polled every 10s"]
        db[("db crate<br/>SQLite")]
        api["API clients<br/><i>PeopleInSpaceApi · AstroviewerApi</i><br/>retries · deadlines · JSON"]
        repo --> db
        repo --> api
    end

    subgraph remote["Remote"]
        direction LR
        backend["<b>backend</b><br/>Ktor / Netty on App Engine<br/><i>/astros.json</i>"]
        spacedevs["The Space Devs API<br/><i>names, bios, images</i>"]
        wheretheiss["wheretheiss.at<br/><i>current ISS position</i>"]
        astroviewer["astroviewer.net<br/><i>predicted ISS orbit</i>"]
    end

    android --> kotlin
    wear --> kotlin
    mcp --> kotlin
    ios --> swift
    winui --> csharp
    web --> wasm
    desktop --> repo
    kotlin --> repo
    swift --> repo
    csharp --> repo
    wasm --> repo

    api --> backend
    api --> wheretheiss
    api --> astroviewer
    backend --> spacedevs

    classDef client fill:#e3f2fd,stroke:#1565c0,color:#0d1b2a
    classDef shared fill:#ede7f6,stroke:#5e35b1,color:#0d1b2a
    classDef data fill:#e8f5e9,stroke:#2e7d32,color:#0d1b2a
    classDef service fill:#fff3e0,stroke:#ef6c00,color:#0d1b2a
    class android,wear,ios,desktop,web,winui,mcp client
    class kotlin,swift,csharp,wasm shared
    class repo,db,api data
    class backend,spacedevs,wheretheiss,astroviewer service
```

Notes on a few of the edges above:

* The desktop app is Rust itself, so it uses `common` directly with no bindings.
* The Wear OS client and the MCP server use the same Kotlin repository wrapper as the Android app
  (Wear has its own Wear-specific view models, the MCP server just reads the people list).
* Only the people list goes through this project's own Ktor backend; the ISS position and predicted
  orbit are fetched from their services directly by the shared code.

### Module overview

| Module | Description |
|---|---|
| `common` | Shared Rust code: repository, API clients, UI states (was the KMP `common` module) |
| `db` | SQLite `People` table (was the SQLDelight `db` module) |
| `ffi` | Builds `common` into the native library for Kotlin, Swift and C#, and generates their bindings (`ffi/build.sh`) |
| `common-kotlin`, `common-android`, `common-jvm` | Kotlin side of the shared code: bindings, OkHttp transport, Flow wrappers, Koin; Android view models and map; JVM natives |
| `app` | Android client (Jetpack Compose), including Glance app widget |
| `wearApp` | Wear OS client (Compose for Wear OS) |
| `PeopleInSpaceSwiftUI` | iOS client (SwiftUI) |
| `desktop` | Desktop client for macOS, Linux and Windows (Rust, egui) |
| `web` | Web client (HTML/TypeScript, shared code compiled to Wasm) |
| `windows/WinUiApp` | Windows client (WinUI 3) |
| `backend` | Ktor server providing the people/ISS data (deployable to Google App Engine) |
| `mcp-server` | Model Context Protocol server exposing the shared code |

### Building and running

Requirements: Rust (with `cargo-ndk` for Android), JDK 17, a recent version of Android Studio (for the Android/Wear clients) and Xcode (for the iOS client).
Build the shared library and bindings first: `ffi/build.sh` (or `ffi/build.sh android|apple|jvm|windows`).

* **Android**: run the `app` configuration from Android Studio (or `./gradlew :app:installDebug`)
* **Wear OS**: run the `wearApp` configuration from Android Studio (or `./gradlew :wearApp:installDebug`)
* **iOS**: open `PeopleInSpaceSwiftUI` in Xcode and run from there
* **Desktop**: `cargo run -p peopleinspace-desktop`
* **Web (Wasm)**: `web/build.sh`, then serve `web/www` (e.g. `python3 -m http.server -d web/www`)
* **Windows (.NET)**: see the [WinUI 3 client guide](windows/README.md) for prerequisites and build, test, and run instructions.

* **Backend**: `./gradlew :backend:run` (or run `Server.kt` directly from Android Studio). After doing that you should then for example be able to open `http://localhost:9090/astros_local.json` in a browser.

Tests can be run with `cargo test -p common -p db -p peopleinspace-desktop`, and there's also a [Maestro](https://maestro.mobile.dev/) UI test
flow shared by the Android and iOS clients, run by CI on an emulator and a simulator
(`maestro test -e APP_ID=dev.johnoreilly.peopleinspace maestro/PeopleInSpace.flow`).

### Backend deployment

Have tested this out in Google App Engine deployment.  Using shadowJar plugin to create an "uber" jar and then deploying it as shown below.  Should be possible to deploy this jar to other services as well.

```
./gradlew :backend:shadowJar
gcloud app deploy backend/build/libs/backend-all.jar --appyaml=backend/src/jvmMain/appengine/app.yaml
```

### Screenshots 

**iOS (SwiftUI)**
<br/>
<img width="738" height="502" alt="Screenshot 2025-08-10 at 22 15 21" src="https://github.com/user-attachments/assets/2befb5b7-7308-409b-b83e-cc510fe72e41" />




**Android (Jetpack Compose)**
<br/>

<img width="719" height="496" alt="Screenshot 2025-08-10 at 22 15 29" src="https://github.com/user-attachments/assets/4d97e95c-be6e-4913-a1a1-369bd7af5d7f" />



**Wear OS (Wear Compose)**
<br/>
<img width="250" alt="Wear OS person list" src="screenshots/wear_person_list.png">
<img width="250" alt="Wear OS list with ISS map edge button" src="screenshots/wear_edge_button.png">
<img width="250" alt="Wear OS ISS position map" src="screenshots/wear_iss_map.png">


**Desktop (egui)**
<br/>
<img width="1000" alt="Desktop client" src="screenshots-rust/desktop-list.png" />



**Web (Wasm)**
<br/>
<img width="800" alt="Web client" src="screenshots-rust/web-details.jpg" />



**MCP**

The `mcp-server` module uses the [Kotlin MCP SDK](https://github.com/modelcontextprotocol/kotlin-sdk) to expose an MCP tools endpoint (returning list of people in space) that
can for example be plugged in to Claude Desktop as shown below.  That module uses the same shared Rust code, through the Kotlin bindings and Koin

![Gry_C3FXkAAxVvN](https://github.com/user-attachments/assets/74c210b9-9a0a-4de8-8845-81380f11e4a5)


To integrate the MCP server with Claude Desktop you need to firstly run gradle `shadowJar` task and then select "Edit Config" under Developer Settings and add something 
like the following (update with your path)

```
{
  "mcpServers": {
    "kotlin-peopleinspace": {
      "command": "java",
      "args": [
        "-jar",
        "<path-to-repo>/mcp-server/build/libs/serverAll.jar",
        "--stdio"
      ]
    }
  }
}
```

### Related posts

* [Minimal Kotlin Multiplatform project using Compose and SwiftUI](https://johnoreilly.dev/posts/minimal-kotlin-platform-compose-swiftui/)
* [Adding some Storage (to) Space](https://johnoreilly.dev/posts/adding-sqldelight-to-peopleinspace/)
* [Kotlin Multiplatform running on macOS](https://johnoreilly.dev/posts/kotlinmultiplatform-macos/)
* [PeopleInSpace hits the web with Kotlin/JS and React](https://johnoreilly.dev/posts/peopleinspace-kotlinjs/)
* [Using Koin in a Kotlin Multiplatform Project](https://johnoreilly.dev/posts/kotlinmultiplatform-koin/)
* [Jetpack Compose for the Desktop!](https://johnoreilly.dev/posts/jetpack-compose-desktop-copy/)
* [Comparing use of LiveData and StateFlow in a Jetpack Compose project](https://johnoreilly.dev/posts/jetpack-compose-stateflow-livedata/)
* [Wrapping Kotlin Flow with Swift Combine Publisher in a Kotlin Multiplatform project](https://johnoreilly.dev/posts/kotlinmultiplatform-swift-combine_publisher-flow/)
* [Using Swift Packages in a Kotlin Multiplatform project](https://johnoreilly.dev/posts/kotlinmultiplatform-swift-package/)
* [Using Swift's new async/await when invoking Kotlin Multiplatform code](https://johnoreilly.dev/posts/swift_async_await_kotlin_coroutines/)
* [Exploring new AWS SDK for Kotlin](https://johnoreilly.dev/posts/aws-sdk-kotlin/)
* [Creating a Swift command line app that consumes Kotlin Multiplatform code](https://johnoreilly.dev/posts/swift-command-line-kotlin-multiplatform/)
* [Exploring New Worlds of UI sharing possibilities in PeopleInSpace using Compose Multiplatform](https://johnoreilly.dev/posts/exploring-compose_multiplatform_sharing_ios/)
* [Moving from SKIE to Swift export in a Kotlin Multiplatform project](https://johnoreilly.dev/posts/peopleinspace-swift-export/)

### Related samples

Note that this repository very much errs on the side of minimalism to help more clearly illustrate key moving parts of a Kotlin
Multiplatform project and also to hopefully help someone just starting to explore KMP to get up and running for first time (and is of course
primarily focused on use of Jetpack Compose and SwiftUI).  If you're at the stage of moving
beyond this then I'd definitely recommend checking out [KaMPKit](https://github.com/touchlab/KaMPKit) from Touchlab.
I also have the following samples that demonstrate the use of a variety of Kotlin Multiplatform libraries (and also use Jetpack Compose and SwiftUI).

*  GalwayBus (https://github.com/joreilly/GalwayBus)
*  Confetti (https://github.com/joreilly/Confetti)
*  BikeShare (https://github.com/joreilly/BikeShare)
*  FantasyPremierLeague (https://github.com/joreilly/FantasyPremierLeague)
*  ClimateTrace (https://github.com/joreilly/ClimateTraceKMP)
*  GeminiKMP (https://github.com/joreilly/GeminiKMP)
*  MortyComposeKMM (https://github.com/joreilly/MortyComposeKMM)
*  StarWars (https://github.com/joreilly/StarWars)
*  WordMasterKMP (https://github.com/joreilly/WordMasterKMP)
*  Chip-8 (https://github.com/joreilly/chip-8)

### Languages, libraries and tools used

* [Kotlin](https://kotlinlang.org/)
* [Kotlin Coroutines](https://kotlinlang.org/docs/reference/coroutines-overview.html)
* [Kotlinx Serialization](https://github.com/Kotlin/kotlinx.serialization)
* [Ktor client library](https://github.com/ktorio/ktor)
* [Android Architecture Components](https://developer.android.com/topic/libraries/architecture/index.html)
* [Koin](https://github.com/InsertKoinIO/koin) (using [Koin Annotations](https://insert-koin.io/docs/reference/koin-annotations/start) and the [Koin compiler plugin](https://insert-koin.io/docs/setup/compiler-plugin/))
* [SQLDelight](https://github.com/cashapp/sqldelight)
* [Jetpack Compose](https://developer.android.com/jetpack/compose)
* [Compose Multiplatform](https://www.jetbrains.com/compose-multiplatform/)
* [Compose for Wear OS](https://developer.android.com/training/wearables/compose)
* [SwiftUI](https://developer.apple.com/documentation/swiftui)
* [Swift Export](https://kotlinlang.org/docs/native-swift-export.html)
* [Coil](https://coil-kt.github.io/coil/)
* [Kermit](https://kermit.touchlab.co/)
* [Maestro](https://maestro.mobile.dev/)
