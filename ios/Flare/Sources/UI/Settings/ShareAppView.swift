import SwiftUI

/// Gives the app itself to another person, without internet.
struct ShareAppView: View {
    @EnvironmentObject private var store: FlareStore
    @State private var file: URL?

    let version: String

    var body: some View {
        List {
            Section {
                Text("1. Send the app file with AirDrop to a Mac, or to your friend's iPhone.")
                Text("2. On a computer, your friend opens the file with Sideloadly or AltStore, and signs in with their own Apple account.")
                Text("3. Scan each other's code, and write.")
            } header: { Text("For an iPhone") } footer: {
                Text("Apple does not let an iPhone install this file alone. With a free Apple account, Flare works for 7 days. Then your friend installs it again.")
            }
            .listRowBackground(Color.card)

            Section {
                if let file {
                    ShareLink(item: file) { Label("Send the app file", systemImage: "square.and.arrow.up") }
                        .buttonStyle(MainButtonStyle())
                } else {
                    ProgressView().frame(maxWidth: .infinity)
                }
            } footer: {
                Text("The file does not hold your name, your messages or your Apple account.")
                    .padding(.horizontal, 16).padding(.top, 8)
            }
                .listRowBackground(Color.clear).listRowInsets(EdgeInsets())

            Section {
                Text("An Android phone needs another file. Somebody with Flare on Android can send it: Settings, then \"Give Flare to a friend\".")
            } header: { Text("For an Android phone") }
                .listRowBackground(Color.card)
        }
        .pageStyle()
        .navigationTitle("Give Flare to a friend")
        .navigationBarTitleDisplayMode(.inline)
        .task {
            guard file == nil else { return }
            do {
                file = try await Task.detached { [version] in try AppCopy.make(version: version) }.value
            } catch {
                store.notice = String(localized: "The phone could not save this. Check that it has free space.")
            }
        }
    }
}
