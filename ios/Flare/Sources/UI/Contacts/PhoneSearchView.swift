import ContactsUI
import SwiftUI

struct PhoneSearchView: View {
    @EnvironmentObject private var store: FlareStore
    @Environment(\.dismiss) private var dismiss
    @State private var mine = ""
    @State private var theirs = ""
    @State private var picks = false

    var body: some View {
        Form {
            Section {
                TextField("Your number", text: $mine).textContentType(.telephoneNumber)
                HStack {
                    TextField("Their number", text: $theirs)
                    Button { picks = true } label: { Image(systemName: "person.crop.circle") }
                        .accessibilityLabel("Choose from your contacts")
                }
            } footer: {
                Text("Both of you do this, each with both numbers. Flare compares the last 7 digits, so the country code does not matter.")
            }
            .keyboardType(.phonePad)
            .listRowBackground(Color.card)
            Section {
                Button("Search for 24 hours") {
                    Task {
                        let search = await store.act { [mine, theirs] in
                            try $0.searchPhone(myNumber: mine, theirNumber: theirs)
                        }
                        guard search != nil else { return }
                        store.notice = String(localized: "Searching")
                        dismiss()
                    }
                }
                .buttonStyle(MainButtonStyle()).listRowInsets(EdgeInsets())
                .disabled(mine.isEmpty || theirs.isEmpty)
            } footer: {
                Text("This is weaker than scanning. Anybody who knows both numbers can answer in their place. Compare the safety number.")
            }
            .listRowBackground(Color.clear)
        }
        .pageStyle()
        .navigationTitle("Phone numbers")
        .sheet(isPresented: $picks) { NumberPicker { theirs = $0 } }
    }
}

/// Apple's own contact list. Flare gets only the one number that the user taps,
/// so it needs no access to the contacts.
private struct NumberPicker: UIViewControllerRepresentable {
    let picked: (String) -> Void

    func makeUIViewController(context: Context) -> CNContactPickerViewController {
        let picker = CNContactPickerViewController()
        picker.displayedPropertyKeys = [CNContactPhoneNumbersKey]
        picker.delegate = context.coordinator
        return picker
    }

    func updateUIViewController(_: CNContactPickerViewController, context: Context) {}
    func makeCoordinator() -> Coordinator { Coordinator(picked) }

    final class Coordinator: NSObject, CNContactPickerDelegate {
        private let picked: (String) -> Void

        init(_ picked: @escaping (String) -> Void) { self.picked = picked }

        func contactPicker(_: CNContactPickerViewController, didSelect property: CNContactProperty) {
            if let number = property.value as? CNPhoneNumber { picked(number.stringValue) }
        }
    }
}
