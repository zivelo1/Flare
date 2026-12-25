import SwiftUI

struct ContactsView: View {
    @EnvironmentObject private var store: FlareStore
    @State private var addPerson = false

    var body: some View {
        List {
            Section {
                Button { addPerson = true } label: { Label("Add a person", systemImage: "person.badge.plus") }
                if !store.requests.isEmpty {
                    NavigationLink(value: Route.requests) {
                        Label("People who want to add you", systemImage: "tray.fill").badge(store.requests.count)
                    }
                }
            }
            .listRowBackground(Color.card)

            if !store.searches.isEmpty {
                Section("Searching") {
                    ForEach(store.searches, id: \.id) { SearchRow(search: $0) }
                }
                .listRowBackground(Color.card)
            }

            Section {
                ForEach(store.contacts, id: \.id) { person in
                    NavigationLink(value: Route.person(person.id)) {
                        HStack(spacing: 12) {
                            Avatar(id: person.id, name: person.name, size: 40)
                            VStack(alignment: .leading, spacing: 2) {
                                NameLabel(name: person.name, verified: person.verified).font(.headline)
                                if !person.ready {
                                    Text("Not ready yet. Come near each other once.").font(.caption).foregroundStyle(.secondary)
                                }
                            }
                        }
                    }
                }
                if store.contacts.isEmpty {
                    Text("Nobody here yet. Add the first person.").foregroundStyle(.secondary)
                }
            }
            .listRowBackground(Color.card)
        }
        .pageStyle()
        .navigationTitle("People")
        .navigationDestination(for: Route.self) { $0.screen }
        .sheet(isPresented: $addPerson) { FindContactView() }
    }
}

private struct SearchRow: View {
    let search: Search
    @EnvironmentObject private var store: FlareStore

    var body: some View {
        HStack {
            VStack(alignment: .leading, spacing: 2) {
                Text(search.label)
                Text("Ends \(Date(timeIntervalSince1970: Double(search.expiresAtMs) / 1000), style: .relative)")
                    .font(.caption).foregroundStyle(.secondary)
            }
            Spacer()
            Button("Stop") { Task { await store.act { try $0.cancelSearch(id: search.id) } } }
                .buttonStyle(.borderless)
        }
    }
}

struct RequestsView: View {
    @EnvironmentObject private var store: FlareStore

    var body: some View {
        List {
            Section {
                ForEach(store.requests, id: \.id) { person in
                    VStack(alignment: .leading, spacing: 12) {
                        HStack(spacing: 12) {
                            Avatar(id: person.id, name: person.name)
                            NameLabel(name: person.name, verified: false).font(.headline)
                        }
                        HStack(spacing: 10) {
                            Button("Decline") { Task { await store.act { try $0.declineRequest(id: person.id) } } }
                                .buttonStyle(QuietButtonStyle())
                            Button("Accept") { Task { await store.act { try $0.acceptRequest(id: person.id) } } }
                                .buttonStyle(MainButtonStyle())
                        }
                    }
                    .padding(.vertical, 6)
                }
                if store.requests.isEmpty { Text("No requests.").foregroundStyle(.secondary) }
            } footer: {
                Text("Anybody can choose any name. Accept only people you expect. They do not see if you decline.")
            }
            .listRowBackground(Color.card)
        }
        .pageStyle()
        .navigationTitle("Requests")
    }
}

struct ContactDetailView: View {
    let id: String
    @EnvironmentObject private var store: FlareStore
    @State private var safetyNumber = ""
    @State private var name = ""
    @State private var renames = false
    @State private var deletes = false

    var body: some View {
        List {
            if let person = store.contacts.first(where: { $0.id == id }) {
                Section {
                    VStack(spacing: 10) {
                        Avatar(id: person.id, name: person.name, size: 84)
                        NameLabel(name: person.name, verified: person.verified).font(.title2.weight(.bold))
                        if person.name != person.profileName {
                            Text("Calls themself \(person.profileName)").font(.footnote).foregroundStyle(.secondary)
                        }
                    }
                    .frame(maxWidth: .infinity)
                }
                .listRowBackground(Color.clear)

                Section {
                    NavigationLink("Write a message", value: Route.chat(id))
                    Button("Change the name") { (name, renames) = (person.name, true) }
                }
                .listRowBackground(Color.card)

                Section {
                    SafetyNumber(digits: safetyNumber)
                    Toggle("The numbers are the same", isOn: Binding(
                        get: { person.verified },
                        set: { on in Task { await store.act { try $0.setVerified(id: id, verified: on) } } }))
                        .tint(.starboard)
                } header: {
                    Text("Safety number")
                } footer: {
                    Text("Compare this number with the one on their phone, face to face or in a call where you know the voice. If it is the same, nobody is between you.")
                }
                .listRowBackground(Color.card)

                Section {
                    Button("Delete this person", role: .destructive) { deletes = true }
                }
                .listRowBackground(Color.card)
            }
        }
        .pageStyle()
        .navigationBarTitleDisplayMode(.inline)
        .task { safetyNumber = await store.run { try $0.safetyNumber(id: id) } ?? "" }
        .alert("Name", isPresented: $renames) {
            TextField("Name", text: $name)
            Button("Save") { Task { await store.act { [name] in try $0.renameContact(id: id, name: name) } } }
            Button("Cancel", role: .cancel) {}
        } message: {
            Text("Only you see this name. Leave it empty to use the name they chose.")
        }
        .alert("Delete this person and your chat?", isPresented: $deletes) {
            Button("Delete", role: .destructive) {
                Task { await store.act { try $0.deleteContact(id: id) } }
            }
            Button("Cancel", role: .cancel) {}
        }
    }
}

/// 60 digits in 12 groups, easy to read aloud.
private struct SafetyNumber: View {
    let digits: String

    var body: some View {
        LazyVGrid(columns: Array(repeating: GridItem(), count: 4), spacing: 10) {
            ForEach(Array(blocks.enumerated()), id: \.offset) { _, block in
                Text(block).font(.system(.title3, design: .monospaced).weight(.medium))
                    .minimumScaleFactor(0.6).lineLimit(1)
            }
        }
        // The same order on all phones, also in Hebrew and Arabic.
        .environment(\.layoutDirection, .leftToRight)
        .padding(.vertical, 8)
        .textSelection(.enabled)
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(Text(blocks.joined(separator: ", ")).speechSpellsOutCharacters())
    }

    private var blocks: [String] {
        stride(from: 0, to: digits.count, by: 5).map { String(digits.dropFirst($0).prefix(5)) }
    }
}
