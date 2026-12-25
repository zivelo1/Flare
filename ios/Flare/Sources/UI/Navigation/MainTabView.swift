import SwiftUI

struct MainTabView: View {
    private enum Tab { case chats, people, nearby }

    @EnvironmentObject private var store: FlareStore
    @State private var tab = Tab.chats
    @State private var chatPath: [Route] = []
    @State private var peoplePath: [Route] = []

    var body: some View {
        TabView(selection: $tab) {
            NavigationStack(path: $chatPath) { ConversationListView() }
                .tabItem { Label("Chats", systemImage: "bubble.left.and.bubble.right.fill") }
                .badge(unread).tag(Tab.chats)
            NavigationStack(path: $peoplePath) { ContactsView() }
                .tabItem { Label("People", systemImage: "person.2.fill") }
                .badge(store.requests.count).tag(Tab.people)
            NavigationStack { NetworkView() }
                .tabItem { Label("Nearby", systemImage: "dot.radiowaves.left.and.right") }
                .tag(Tab.nearby)
        }
        .onChange(of: store.chatToOpen) { chat in
            guard let chat else { return }
            (tab, chatPath) = (.chats, [.chat(chat)])
            store.chatToOpen = nil
        }
        .onChange(of: store.revision) { _ in
            (chatPath, peoplePath) = (withoutDeleted(chatPath), withoutDeleted(peoplePath))
        }
        .overlay(alignment: .bottom) { NoticeView() }
        .sheet(item: $store.openedInvite) {
            AddInviteView(invite: $0, inPerson: false).overlay(alignment: .bottom) { NoticeView() }
        }
    }

    /// Closes the pages of a chat, a person or a group that was deleted.
    private func withoutDeleted(_ path: [Route]) -> [Route] {
        Array(path.prefix { route in
            switch route {
            case let .chat(id): return id == broadcastConversation() || store.conversations.contains { $0.id == id }
            case let .person(id): return store.contacts.contains { $0.id == id }
            case let .group(id): return store.groups.contains { $0.id == id }
            case .requests, .settings, .lock: return true
            }
        })
    }

    private var unread: Int {
        store.conversations.reduce(0) { $0 + Int($1.unread) }
    }
}

/// A short message over the tab bar. It goes away alone. A sheet covers it, so
/// each sheet that can cause a message has its own.
struct NoticeView: View {
    @EnvironmentObject private var store: FlareStore

    var body: some View {
        if let notice = store.notice {
            Text(notice)
                .font(.subheadline.weight(.semibold))
                .foregroundStyle(Color.night)
                .padding(.horizontal, 18).padding(.vertical, 12)
                .background(Color.glow, in: RoundedRectangle(cornerRadius: 16, style: .continuous))
                .padding(.horizontal, 20).padding(.bottom, 64)
                .transition(.move(edge: .bottom).combined(with: .opacity))
                .onTapGesture { store.notice = nil }
                .task(id: notice) {
                    try? await Task.sleep(nanoseconds: 4_000_000_000)
                    if !Task.isCancelled { store.notice = nil }
                }
        }
    }
}
