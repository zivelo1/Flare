import SwiftUI

struct SettingsView: View {
    @EnvironmentObject private var model: AppModel
    @EnvironmentObject private var store: FlareStore
    @AppStorage(Constants.settingReadReceipts) private var readReceipts = false
    @AppStorage(Constants.settingBatterySaver) private var batterySaver = false
    @State private var name = ""
    @State private var renames = false
    @State private var erases = false
    @Environment(\.openURL) private var openURL

    var body: some View {
        List {
            Section {
                Button { (name, renames) = (store.name, true) } label: {
                    LabeledContent("Your name", value: store.name).contentShape(Rectangle())
                }
                .buttonStyle(.plain)
            } footer: { Text("People you add see this name.") }
                .listRowBackground(Color.card)

            Section {
                NavigationLink(value: Route.lock) {
                    HStack {
                        Text("App lock")
                        Spacer()
                        Text(model.lock == nil ? "Off" : "On").foregroundStyle(.secondary)
                    }
                }
                Toggle("Tell others when I read a message", isOn: $readReceipts).tint(.starboard)
                Button("Cancel all invites I sent") {
                    Task {
                        if await store.act({ try $0.resetInvites() }) != nil {
                            store.notice = String(localized: "Old invites do not work any more.")
                        }
                    }
                }
            } header: { Text("Privacy") }
                .listRowBackground(Color.card)

            Section {
                Toggle("Save battery", isOn: $batterySaver).tint(.starboard)
                    .onChange(of: batterySaver) { store.setBatterySaver($0) }
            } footer: { Text("Flare searches for phones less often. Messages can take longer.") }
                .listRowBackground(Color.card)

            // iOS itself shows the list of languages.
            Section {
                Button("Language") { openURL(URL(string: UIApplication.openSettingsURLString)!) }
            }
            .listRowBackground(Color.card)

            Section {
                LabeledContent("Version", value: Self.version)
                NavigationLink("Give Flare to a friend") { ShareAppView(version: Self.version) }
                Link("Source code", destination: Self.source)
                NavigationLink("Licences") { LicencesView() }
            } header: { Text("About Flare") } footer: {
                Text("Flare is free software. No independent expert has checked its security yet. Do not trust it with your life.")
            }
            .listRowBackground(Color.card)

            Section {
                Button("Erase all data", role: .destructive) { erases = true }
            }
            .listRowBackground(Color.card)
        }
        .pageStyle()
        .navigationTitle("Settings")
        .alert("Your name", isPresented: $renames) {
            TextField("Name", text: $name)
            Button("Save") { rename() }
            Button("Cancel", role: .cancel) {}
        }
        .alert("Erase all Flare data on this phone?", isPresented: $erases) {
            Button("Erase everything", role: .destructive) { model.eraseEverything() }
            Button("Cancel", role: .cancel) {}
        } message: {
            Text("Messages, contacts and your identity are deleted. You cannot undo this.")
        }
    }

    private func rename() {
        let name = name.trimmingCharacters(in: .whitespaces)
        guard !name.isEmpty else { return }
        Task { await store.act { try $0.setMyName(name: name) } }
    }

    private static let version = Bundle.main.infoDictionary?["CFBundleShortVersionString"] as? String ?? ""
    private static let source = URL(string: "https://github.com/zivelo1/Flare")!
}

private struct LicencesView: View {
    var body: some View {
        ScrollView {
            Text(verbatim: """
            Flare is free software under the GNU General Public License, version 3.

            It uses libsignal by Signal Messenger, LLC, under the GNU Affero General Public License, \
            version 3. Flare is not connected with Signal and is not approved by Signal.

            Other parts: SQLCipher (BSD), UniFFI (MPL 2.0), and Rust libraries \
            under the MIT, Apache 2.0 and BSD licences.

            You may use, study, share and change this app. The complete source code is at \
            github.com/zivelo1/Flare. There is no warranty.
            """)
            .frame(maxWidth: .infinity, alignment: .leading)
            .cardStyle().padding(16)
        }
        .background(Color.page.ignoresSafeArea())
        .navigationTitle("Licences")
    }
}
