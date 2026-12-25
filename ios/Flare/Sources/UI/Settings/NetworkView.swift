import SwiftUI

struct NetworkView: View {
    @EnvironmentObject private var store: FlareStore

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 14) {
                HorizonView(phones: Int(store.stats.neighbours), height: 260)
                if let problem = store.problem {
                    ProblemCard(problem: problem).cardStyle()
                } else if store.stats.clockMayBeWrong {
                    ClockCard().cardStyle()
                }
                VStack(spacing: 14) {
                    fact("Your messages on their way", "\(store.stats.undelivered)")
                    Divider()
                    fact("Messages you carry for others", "\(store.stats.carriedPackets)")
                    Divider()
                    fact("Memory for that", Int64(store.stats.carriedBytes).formatted(.byteCount(style: .memory, spellsOutZero: false)))
                }
                .cardStyle()
                VStack(alignment: .leading, spacing: 8) {
                    Text("How it works").font(.headline)
                    Text("Your message jumps from phone to phone until it finds the right one. Each phone carries it for up to 24 hours. Only the right phone can open it. The others cannot see who wrote it, or for whom.")
                        .font(.subheadline).foregroundStyle(.secondary)
                    Text("Range: about 10 to 50 metres from phone to phone.")
                        .font(.subheadline).foregroundStyle(.secondary)
                    Text("Keep Flare open. In the background, an iPhone finds fewer phones.")
                        .font(.subheadline).foregroundStyle(.secondary)
                }
                .cardStyle()
            }
            .padding(16)
        }
        .background(Color.page.ignoresSafeArea())
        .navigationTitle("Nearby")
    }

    private func fact(_ title: LocalizedStringKey, _ value: String) -> some View {
        HStack {
            Text(title)
            Spacer()
            Text(value).font(.headline.monospacedDigit())
        }
        .accessibilityElement(children: .combine)
    }
}

/// Phones with a wrong time refuse each other's packets.
struct ClockCard: View {
    var body: some View {
        VStack(alignment: .leading, spacing: 10) {
            Text("Check the date and the time").font(.headline)
            Text("This phone and a phone near you have different times. With a wrong time, messages do not arrive.")
                .font(.subheadline).foregroundStyle(.secondary)
        }
        .frame(maxWidth: .infinity, alignment: .leading)
    }
}

/// Says why this phone cannot reach others, with a button that helps.
struct ProblemCard: View {
    let problem: RadioProblem
    @Environment(\.openURL) private var openURL

    var body: some View {
        VStack(alignment: .leading, spacing: 10) {
            Text(title).font(.headline)
            Text(text).font(.subheadline).foregroundStyle(.secondary)
            if problem == .notAllowed, let settings = URL(string: UIApplication.openSettingsURLString) {
                Button("Open settings") { openURL(settings) }.buttonStyle(MainButtonStyle())
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
    }

    private var title: LocalizedStringKey {
        switch problem {
        case .off: return "Bluetooth is off"
        case .notAllowed: return "Flare needs your permission"
        case .missing: return "No Bluetooth"
        }
    }

    private var text: LocalizedStringKey {
        switch problem {
        case .off: return "Flare sends messages with Bluetooth. Switch it on to reach other phones."
        case .notAllowed: return "Flare finds other phones with Bluetooth. Allow it in the phone's settings."
        case .missing: return "This phone has no Bluetooth. Flare cannot send messages with it."
        }
    }
}
