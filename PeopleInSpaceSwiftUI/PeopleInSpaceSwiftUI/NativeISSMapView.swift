import SwiftUI
import MapKit

struct NativeISSMapView: View {
    let position: IssPosition

    var body: some View {
        let coordinate = CLLocationCoordinate2D(latitude: position.latitude, longitude: position.longitude)
        Map(position: .constant(.region(MKCoordinateRegion(
            center: coordinate,
            span: MKCoordinateSpan(latitudeDelta: 150, longitudeDelta: 150)
        )))) {
            Marker("ISS", coordinate: coordinate)
        }
    }
}
