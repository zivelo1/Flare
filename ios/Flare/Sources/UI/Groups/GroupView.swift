import SwiftUI

struct GroupView: View {
    let id: String
    @EnvironmentObject private var store: FlareStore
    @State private var leaves = false

    var body: some View {
        List {
            if let group = store.groups.first(where: { $0.id == id }) {
                Section {
                    VStack(spacing: 10) {
                        Avatar(id: group.id, name: group.name, kind: .group, size: 84)
                        Text(group.name).font(.title2.weight(.bold))
                    }
                    .frame(maxWidth: .infinity)
                }
                .listRowBackground(Color.clear)

                Section("People") {
                    ForEach(group.members, id: \.id) { member in
                        HStack(spacing: 12) {
                            Avatar(id: member.id, name: member.name, size: 36)
                            Text(member.name)
                            Spacer()
                            if group.iAmAdmin, group.active, member.id != store.node.myId() {
                                Button("Remove", role: .destructive) {
                                    Task { await store.act { try $0.removeGroupMember(groupId: id, memberId: member.id) } }
                                }
                                .buttonStyle(.borderless).font(.subheadline)
                            }
                        }
                    }
                    if group.iAmAdmin, group.active, !others(group).isEmpty {
                        Menu("Add a person") {
                            ForEach(others(group), id: \.id) { person in
                                Button(person.name) {
                                    Task { await store.act { try $0.addGroupMember(groupId: id, contactId: person.id) } }
                                }
                            }
                        }
                    }
                }
                .listRowBackground(Color.card)

                Section {
                    if group.active {
                        Button(group.iAmAdmin ? "End the group" : "Leave the group", role: .destructive) { leaves = true }
                    } else {
                        Button("Delete the chat", role: .destructive) {
                            Task { await store.act { try $0.deleteGroup(groupId: id) } }
                        }
                    }
                }
                .listRowBackground(Color.card)
                .alert(
                    group.iAmAdmin ? "End the group for everybody?" : "Leave this group?",
                    isPresented: $leaves
                ) {
                    Button(group.iAmAdmin ? "End the group" : "Leave the group", role: .destructive) {
                        Task { await store.act { try $0.leaveGroup(groupId: id) } }
                    }
                    Button("Cancel", role: .cancel) {}
                }
            } else {
                Text("This group was deleted.").foregroundStyle(.secondary).listRowBackground(Color.card)
            }
        }
        .pageStyle()
        .navigationBarTitleDisplayMode(.inline)
    }

    private func others(_ group: GroupInfo) -> [Contact] {
        let inside = Set(group.members.map(\.id))
        return store.contacts.filter { !inside.contains($0.id) }
    }
}
