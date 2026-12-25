import SwiftUI

struct CreateGroupView: View {
    @EnvironmentObject private var store: FlareStore
    @Environment(\.dismiss) private var dismiss
    @State private var name = ""
    @State private var chosen: Set<String> = []
    @State private var saving = false

    var body: some View {
        NavigationStack {
            Form {
                Section { TextField("Group name", text: $name) }.listRowBackground(Color.card)
                Section {
                    PeoplePicker(people: store.contacts, chosen: $chosen)
                } footer: {
                    Text("Up to \(maxGroupMembers()) people. Only you can add or remove people later.")
                }
                .listRowBackground(Color.card)
            }
            .pageStyle()
            .navigationTitle("New group")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) { Button("Cancel") { dismiss() } }
                ToolbarItem(placement: .confirmationAction) {
                    Button("Create") {
                        saving = true
                        Task {
                            let group = await store.act { [name, chosen] in
                                try $0.createGroup(name: name, memberIds: Array(chosen))
                            }
                            saving = false
                            guard let group else { return }
                            dismiss()
                            store.chatToOpen = group.id
                        }
                    }
                    .disabled(saving || chosen.isEmpty || name.trimmingCharacters(in: .whitespaces).isEmpty)
                }
            }
        }
        .overlay(alignment: .bottom) { NoticeView() }
    }
}

private struct PeoplePicker: View {
    let people: [Contact]
    @Binding var chosen: Set<String>

    var body: some View {
        if people.isEmpty { Text("Add people first.").foregroundStyle(.secondary) }
        ForEach(people, id: \.id) { person in
            Toggle(isOn: isChosen(person.id)) {
                HStack(spacing: 12) {
                    Avatar(id: person.id, name: person.name, size: 36)
                    NameLabel(name: person.name, verified: person.verified)
                }
            }
            .toggleStyle(CheckStyle())
        }
    }

    private func isChosen(_ id: String) -> Binding<Bool> {
        Binding { chosen.contains(id) } set: { on in
            if on { chosen.insert(id) } else { chosen.remove(id) }
        }
    }
}

/// A row with a check mark. For a screen reader it is a switch.
private struct CheckStyle: ToggleStyle {
    func makeBody(configuration: Configuration) -> some View {
        Button { configuration.isOn.toggle() } label: {
            HStack {
                configuration.label
                Spacer()
                Image(systemName: configuration.isOn ? "checkmark.circle.fill" : "circle")
                    .font(.title3).foregroundStyle(configuration.isOn ? Color.starboard : .secondary)
                    // The switch itself says on or off.
                    .accessibilityHidden(true)
            }
            // The empty space between the name and the circle must work too.
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
    }
}
