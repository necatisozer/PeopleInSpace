import SwiftUI

/// Was a Compose Multiplatform screen (`ISSPositionContent`) hosted in a UIViewController.
/// Without KMP it is plain SwiftUI: a coordinates card above the MapKit map.
struct ISSPositionScreen: View {
    @State var viewModel = ISSPositionViewModel()

    var body: some View {
        NavigationView {
            VStack(spacing: 0) {
                HStack {
                    coordinate("Latitude", viewModel.position.latitude)
                    Spacer()
                    coordinate("Longitude", viewModel.position.longitude)
                }
                .padding()
                .background(RoundedRectangle(cornerRadius: 12).fill(Color(.secondarySystemBackground)))
                .padding()

                NativeISSMapView(position: viewModel.position)
            }
            .navigationBarTitle(Text("ISS Position"))
            .navigationBarTitleDisplayMode(.inline)
        }
        // Polling runs in Rust while this screen is visible and stops when it goes away.
        .task { await viewModel.observe() }
    }

    private func coordinate(_ label: String, _ value: Double) -> some View {
        VStack(alignment: .leading, spacing: 4) {
            Text(label).font(.caption).foregroundColor(.secondary)
            Text(value.formatted(.number.precision(.fractionLength(4))))
                .font(.title3.monospacedDigit().weight(.semibold))
                .accessibilityIdentifier(label.lowercased())
        }
    }
}
