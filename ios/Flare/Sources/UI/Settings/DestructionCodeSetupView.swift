import LocalAuthentication
import SwiftUI

/// One code opens Flare. If the user wants, a second one erases everything.
struct DestructionCodeSetupView: View {
    @EnvironmentObject private var model: AppModel
    @State private var unlock = ""
    @State private var unlockAgain = ""
    @State private var canErase = false
    @State private var erase = ""
    @State private var eraseAgain = ""
    @State private var biometrics = false
    @State private var saving = false
    @State private var problem: String?

    var body: some View {
        Form {
            if model.lock == nil { setup } else { active }
        }
        .pageStyle()
        .navigationTitle("App lock")
    }

    @ViewBuilder private var active: some View {
        Section {
            Label("The lock is on", systemImage: "lock.fill").foregroundStyle(Color.starboard)
            Button("Lock now") { model.lockNow() }
            Button("Switch the lock off", role: .destructive) { change(nil) }
            if let problem { Text(problem).foregroundStyle(Color.port) }
        } footer: {
            Text("Flare locks each time you leave it. If you set an erase code, it deletes everything and opens an empty Flare.")
        }
        .listRowBackground(Color.card)
    }

    @ViewBuilder private var setup: some View {
        Section {
            SecureField("Unlock code", text: $unlock).accessibilityLabel("Unlock code")
            SecureField("Unlock code again", text: $unlockAgain).accessibilityLabel("Unlock code again")
        } header: {
            Text("Unlock code")
        } footer: {
            Text("Opens Flare. At least \(Constants.minCodeLength) characters. If you forget it, nobody can help you.")
        }
        .textContentType(.oneTimeCode)
        .listRowBackground(Color.card)

        Section {
            Toggle("Add an erase code", isOn: $canErase.animation()).tint(.starboard)
            if canErase {
                SecureField("Erase code", text: $erase).accessibilityLabel("Erase code")
                SecureField("Erase code again", text: $eraseAgain).accessibilityLabel("Erase code again")
            }
        } footer: {
            Text("If somebody forces you to open Flare, enter this code. It deletes messages, contacts and your identity at once. You cannot undo it.")
        }
        .textContentType(.oneTimeCode)
        .listRowBackground(Color.card)

        Section {
            Toggle("Open with fingerprint or face", isOn: $biometrics).tint(.starboard)
        } footer: {
            Text("Easier, but somebody can force you to use your finger or face.")
        }
        .listRowBackground(Color.card)

        Section {
            Button(saving ? "Saving…" : "Switch the lock on", action: save)
                .buttonStyle(MainButtonStyle()).listRowInsets(EdgeInsets())
                .disabled(mistake != nil || saving)
        } footer: {
            Text(problem ?? mistake ?? "")
        }
        .listRowBackground(Color.clear)
    }

    private var mistake: String? {
        if unlock.count < Constants.minCodeLength || canErase && erase.count < Constants.minCodeLength {
            return String(localized: "Each code needs at least \(Constants.minCodeLength) characters.")
        }
        if unlock != unlockAgain { return String(localized: "The two unlock codes are different.") }
        guard canErase else { return nil }
        if erase != eraseAgain { return String(localized: "The two erase codes are different.") }
        if unlock == erase { return String(localized: "The unlock code and the erase code must be different.") }
        return nil
    }

    private func save() {
        saving = true
        Task {
            let (unlock, erase, biometrics) = (unlock, canErase ? erase : nil, biometrics)
            // The slow hash must not stop the screen.
            let lock = await Task.detached {
                Result { try AppLock(unlockCode: unlock, eraseCode: erase, biometrics: biometrics) }
            }.value
            saving = false
            switch lock {
            case let .success(lock): change(lock)
            case let .failure(error): problem = error.localizedDescription
            }
        }
    }

    private func change(_ lock: AppLock?) {
        do {
            try model.setLock(lock)
            (unlock, unlockAgain, canErase, erase, eraseAgain, problem) = ("", "", false, "", "", nil)
        } catch {
            problem = error.localizedDescription
        }
    }
}
