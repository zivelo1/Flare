import SwiftUI

struct SharedPhraseSearchView: View {
    @EnvironmentObject private var store: FlareStore
    @Environment(\.dismiss) private var dismiss
    @State private var phrase = ""

    var body: some View {
        Form {
            Section {
                TextField("Secret phrase", text: $phrase, axis: .vertical)
                    .textInputAutocapitalization(.never).autocorrectionDisabled()
            } footer: {
                Text("Agree on a phrase that nobody else can guess, at least \(minPhraseChars()) characters. For example, something only the two of you did together. Both of you type the same phrase.")
            }
            .listRowBackground(Color.card)
            Section {
                Button("Search for 24 hours") {
                    Task {
                        if await store.act({ [phrase] in try $0.searchPhrase(phrase: phrase) }) != nil {
                            store.notice = String(localized: "Searching")
                            dismiss()
                        }
                    }
                }
                .buttonStyle(MainButtonStyle()).listRowInsets(EdgeInsets())
                .disabled(phrase.trimmingCharacters(in: .whitespaces).count < Int(minPhraseChars()))
            } footer: {
                Text("The phrase itself is never sent. A match shows that somebody knows the phrase. Compare the safety number to be sure who it is.")
            }
            .listRowBackground(Color.clear)
        }
        .pageStyle()
        .navigationTitle("Secret phrase")
    }
}
