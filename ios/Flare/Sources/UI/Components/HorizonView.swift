import SwiftUI

/// The sea at night. Your flare is in the middle, and each light on the horizon
/// is one phone in range. The place of a light has no meaning: Flare does not
/// know where the other phones are.
struct HorizonView: View {
    let phones: Int
    var height: CGFloat = 148
    /// Only a picture: the number is not real, so no text and no voice says it.
    var decoration = false
    @Environment(\.accessibilityReduceMotion) private var still

    /// More lights than this only make the picture unclear.
    private static let mostLights = 9
    /// The sky takes this part of the height.
    private static let sky: CGFloat = 0.42
    /// The light on the water needs this much room above the text.
    private static let water: CGFloat = 28

    var body: some View {
        ZStack(alignment: .bottomLeading) {
            LinearGradient(colors: [.night, .dusk], startPoint: .top, endPoint: .bottom)
            TimelineView(.animation(minimumInterval: 1 / 20, paused: still)) { time in
                Canvas { context, size in
                    draw(context, size, time.date.timeIntervalSinceReferenceDate)
                }
            }
            if !decoration {
                VStack(alignment: .leading, spacing: 2) {
                    Text(title).font(.headline)
                    if phones == 0 {
                        Text("Messages wait here and go out when a phone comes near.")
                            .font(.footnote).foregroundStyle(.white.opacity(0.75))
                    }
                }
                .foregroundStyle(.white)
                .padding([.horizontal, .bottom], 16)
                .padding(.top, height * Self.sky + Self.water)
            }
        }
        .frame(minHeight: height)
        .fixedSize(horizontal: false, vertical: true)
        .clipShape(shape)
        // On a dark page the sea has the colour of the page.
        .overlay(shape.strokeBorder(.white.opacity(0.1)))
        .accessibilityElement(children: .combine)
        .accessibilityHidden(decoration)
    }

    private var shape: RoundedRectangle { RoundedRectangle(cornerRadius: 24, style: .continuous) }

    private var title: LocalizedStringKey {
        phones == 0 ? "No phone in range" : "\(phones) phones in range"
    }

    private func draw(_ context: GraphicsContext, _ size: CGSize, _ time: Double) {
        let horizon = height * Self.sky
        let sea = CGRect(x: 0, y: horizon, width: size.width, height: size.height - horizon)
        context.fill(Path(sea), with: .linearGradient(
            Gradient(colors: [Color.nightSea.opacity(0.75), .nightSea]),
            startPoint: CGPoint(x: 0, y: horizon), endPoint: CGPoint(x: 0, y: size.height)))

        // Your flare, slowly brighter and darker.
        let pulse = still ? 0.85 : 0.8 + 0.2 * sin(time * 1.3)
        let flare = CGPoint(x: size.width * 0.5, y: height * 0.24)
        light(context, at: flare, radius: 4.5, glow: 46, color: .flare, strength: pulse)
        reflect(context, x: flare.x, from: horizon, width: 26, color: .flare, strength: pulse * 0.6)

        for index in 0..<min(phones, Self.mostLights) {
            let x = size.width * Self.place(index)
            let shine = still ? 0.9 : 0.75 + 0.25 * sin(time * 1.9 + Double(index) * 1.7)
            light(context, at: CGPoint(x: x, y: horizon - 1), radius: 2.8, glow: 15, color: .glow, strength: shine)
            reflect(context, x: x, from: horizon, width: 8, color: .glow, strength: shine * 0.5)
        }
    }

    /// Spreads the lights over the width. The golden ratio keeps them apart.
    private static func place(_ index: Int) -> CGFloat {
        let step = (Double(index + 1) * 0.618).truncatingRemainder(dividingBy: 1)
        return 0.06 + 0.88 * step
    }

    private func light(
        _ context: GraphicsContext, at point: CGPoint, radius: CGFloat, glow: CGFloat, color: Color, strength: Double
    ) {
        let halo = CGRect(x: point.x - glow, y: point.y - glow, width: glow * 2, height: glow * 2)
        context.fill(Path(ellipseIn: halo), with: .radialGradient(
            Gradient(colors: [color.opacity(0.55 * strength), color.opacity(0)]),
            center: point, startRadius: 0, endRadius: glow))
        let core = CGRect(x: point.x - radius, y: point.y - radius, width: radius * 2, height: radius * 2)
        context.fill(Path(ellipseIn: core), with: .color(.white.opacity(0.7 + 0.3 * strength)))
    }

    private func reflect(
        _ context: GraphicsContext, x: CGFloat, from horizon: CGFloat, width: CGFloat, color: Color, strength: Double
    ) {
        for step in 0..<4 {
            let wide = width * (1 - CGFloat(step) * 0.2)
            let line = CGRect(x: x - wide / 2, y: horizon + 5 + CGFloat(step) * 6, width: wide, height: 1.4)
            context.fill(
                Path(roundedRect: line, cornerRadius: 0.7),
                with: .color(color.opacity(strength * (1 - Double(step) * 0.22))))
        }
    }
}
