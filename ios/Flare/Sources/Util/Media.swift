import ImageIO
import UIKit
import UniformTypeIdentifiers

enum Media {
    /// Opens a photo from a message. It comes from another phone, so only the
    /// format that Flare sends is accepted. A small file may claim a giant size,
    /// so the photo is never opened larger than the limit.
    static func open(_ data: Data) -> UIImage? {
        let hint = [kCGImageSourceTypeIdentifierHint: UTType.jpeg.identifier] as CFDictionary
        guard data.starts(with: [0xFF, 0xD8, 0xFF]),
              let source = CGImageSourceCreateWithData(data as CFData, hint),
              CGImageSourceGetType(source) as String? == UTType.jpeg.identifier
        else { return nil }
        let options: [CFString: Any] = [
            kCGImageSourceCreateThumbnailFromImageAlways: true,
            kCGImageSourceCreateThumbnailWithTransform: true,
            kCGImageSourceShouldCacheImmediately: true,
            kCGImageSourceThumbnailMaxPixelSize: Constants.photoOpenSide,
        ]
        return CGImageSourceCreateThumbnailAtIndex(source, 0, options as CFDictionary).map(UIImage.init(cgImage:))
    }

    /// Makes a photo small enough for the mesh. Drawing it again also removes
    /// the place and the time that cameras write into a photo.
    static func compress(_ photo: UIImage, limit: Int) -> Data? {
        var side = Constants.photoMaxSide
        while side >= Constants.photoSmallestSide {
            let small = resize(photo, longestSide: side)
            for quality in Constants.photoQualities {
                if let data = small.jpegData(compressionQuality: quality), data.count <= limit { return data }
            }
            side *= 0.75
        }
        return nil
    }

    private static func resize(_ photo: UIImage, longestSide: CGFloat) -> UIImage {
        let scale = min(1, longestSide / max(photo.size.width, photo.size.height))
        let size = CGSize(width: photo.size.width * scale, height: photo.size.height * scale)
        let format = UIGraphicsImageRendererFormat()
        format.scale = 1
        format.opaque = true
        return UIGraphicsImageRenderer(size: size, format: format).image { _ in
            photo.draw(in: CGRect(origin: .zero, size: size))
        }
    }
}
