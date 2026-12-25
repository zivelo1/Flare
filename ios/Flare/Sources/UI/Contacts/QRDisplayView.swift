import CoreImage.CIFilterBuiltins
import SwiftUI

/// Your code. A phone that scans it can add you without a request.
struct QRDisplayView: View {
    let invite: String
    let name: String

    var body: some View {
        VStack(spacing: 14) {
            if let code = Self.code(invite) {
                Image(uiImage: code).interpolation(.none).resizable().scaledToFit()
                    .padding(14)
                    .background(.white, in: RoundedRectangle(cornerRadius: 18, style: .continuous))
                    .accessibilityLabel("Your code")
            }
            Text(name).font(.headline)
            Text("The other person scans this with Flare. Show it only to people you want to talk to.")
                .font(.footnote).opacity(0.75).multilineTextAlignment(.center)
        }
        .foregroundStyle(.white)
        .padding(24).frame(maxWidth: .infinity)
        .background(
            LinearGradient(colors: [.night, .dusk], startPoint: .top, endPoint: .bottom),
            in: RoundedRectangle(cornerRadius: 28, style: .continuous))
    }

    private static func code(_ text: String) -> UIImage? {
        guard !text.isEmpty else { return nil }
        let filter = CIFilter.qrCodeGenerator()
        filter.message = Data(text.utf8)
        filter.correctionLevel = "M"
        guard let image = filter.outputImage,
              let pixels = CIContext().createCGImage(image, from: image.extent) else { return nil }
        return UIImage(cgImage: pixels)
    }
}
