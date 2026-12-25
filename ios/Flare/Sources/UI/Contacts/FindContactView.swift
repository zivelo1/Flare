import SwiftUI

/// All ways to add a person. The safest one, scanning, is first.
struct FindContactView: View {
    @EnvironmentObject private var store: FlareStore
    @Environment(\.dismiss) private var dismiss
    @State private var invite = ""
    @State private var scanned: FlareStore.OpenedInvite?

    var body: some View {
        NavigationStack {
            ScrollView {
                VStack(spacing: 16) {
                    QRDisplayView(invite: invite, name: store.name)
                    NavigationLink { QRScannerView { await open($0, inPerson: true) } } label: {
                        Label("Scan their code", systemImage: "qrcode.viewfinder")
                    }
                    .buttonStyle(MainButtonStyle())

                    VStack(spacing: 0) {
                        if !invite.isEmpty {
                            ShareLink(item: invite) { row("Send my invite", "By any other app. It works for 7 days.", "square.and.arrow.up") }
                        }
                        Divider().padding(.leading, 60)
                        HStack(spacing: 0) {
                            row("Paste an invite", "Copy the invite in the other app first.", "link")
                            PasteButton(payloadType: String.self) { texts in
                                if let text = texts.first { Task { @MainActor in await open(text, inPerson: false) } }
                            }
                            .labelStyle(.titleOnly).tint(.dusk).padding(.trailing, 14)
                        }
                        Divider().padding(.leading, 60)
                        NavigationLink { SharedPhraseSearchView() } label: {
                            row("Use a secret phrase", "For somebody in range, when you cannot scan.", "text.bubble")
                        }
                        Divider().padding(.leading, 60)
                        NavigationLink { PhoneSearchView() } label: {
                            row("Use phone numbers", "If you both know the other's number.", "phone")
                        }
                    }
                    .buttonStyle(.plain)
                    .background(Color.card, in: RoundedRectangle(cornerRadius: 20, style: .continuous))
                }
                .padding(16)
            }
            .background(Color.page.ignoresSafeArea())
            .navigationTitle("Add a person")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar { ToolbarItem(placement: .cancellationAction) { Button("Cancel") { dismiss() } } }
            .navigationDestination(isPresented: Binding(get: { scanned != nil }, set: { if !$0 { scanned = nil } })) {
                if let scanned { AddInviteView(invite: scanned, inPerson: inPerson) { dismiss() } }
            }
            .task { invite = await store.run { try $0.myInvite() } ?? "" }
        }
        .overlay(alignment: .bottom) { NoticeView() }
    }

    @State private var inPerson = false

    @discardableResult
    private func open(_ link: String, inPerson: Bool) async -> Bool {
        guard let preview = await store.run({ try $0.previewInvite(link: link) }) else { return false }
        self.inPerson = inPerson
        scanned = .init(link: link, preview: preview)
        return true
    }

    private func row(_ title: LocalizedStringKey, _ text: LocalizedStringKey, _ icon: String) -> some View {
        HStack(spacing: 14) {
            Image(systemName: icon).font(.title3).foregroundStyle(Color.flareText).frame(width: 32)
            VStack(alignment: .leading, spacing: 2) {
                Text(title).font(.headline)
                Text(text).font(.footnote).foregroundStyle(.secondary)
            }
            Spacer()
        }
        .contentShape(Rectangle()).padding(14)
    }
}

/// Asks before a person is added, also when the invite came from a link.
struct AddInviteView: View {
    let invite: FlareStore.OpenedInvite
    let inPerson: Bool
    var done: () -> Void = {}
    @EnvironmentObject private var store: FlareStore
    @Environment(\.dismiss) private var dismiss

    var body: some View {
        VStack(spacing: 16) {
            Spacer()
            Avatar(id: invite.preview.id, name: invite.preview.name, size: 96)
            Text(invite.preview.name.isEmpty ? String(localized: "No name") : invite.preview.name).display(.title)
            Group {
                if invite.preview.alreadyAContact {
                    Text("This person is already in your list.")
                } else if inPerson {
                    Text("You scanned this from their screen, so Flare marks this person as verified.")
                } else {
                    Text("This invite came through another app. Anybody could have changed it on the way. Compare the safety number before you trust it.")
                }
            }
            .multilineTextAlignment(.center).foregroundStyle(.secondary)
            Spacer()
            Button("Add") {
                Task {
                    guard let person = await store.act({ try $0.addContact(link: invite.link, inPerson: inPerson) })
                    else { return }
                    dismiss()
                    done()
                    store.chatToOpen = person.id
                }
            }
            .buttonStyle(MainButtonStyle()).disabled(invite.preview.alreadyAContact && !inPerson)
            Button("Cancel") { dismiss() }.buttonStyle(QuietButtonStyle())
        }
        .padding(24)
        .background(Color.page.ignoresSafeArea())
    }
}
