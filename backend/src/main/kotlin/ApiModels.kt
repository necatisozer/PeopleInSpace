import kotlinx.serialization.Serializable

// The JSON this server returns. They were the shared KMP models before; the shared models are
// Rust now, and Rust types are not kotlinx-serializable, so the server keeps its API contract
// here. Same names, fields and defaults as before, so the JSON it writes is unchanged.

@Serializable
data class AstroResult(val message: String, val number: Int, val people: List<Assignment>)

@Serializable
data class Assignment(
    val craft: String,
    val name: String,
    var personImageUrl: String? = "",
    var personBio: String? = "",
    var nationality: String = "",
)

@Serializable
data class IssPosition(val latitude: Double, val longitude: Double)
