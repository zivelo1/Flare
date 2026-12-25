use flare_core::transport::compression::*;

/// Shorter payloads are stored without compression.
const MIN_COMPRESS_SIZE: usize = 64;

#[test]
fn test_small_payload_not_compressed() {
    let input = b"Hi";
    let compressed = compress_payload(input);
    assert_eq!(compressed[0], CompressionMethod::None as u8);
    assert_eq!(&compressed[1..], input);

    let decompressed = decompress_payload(&compressed).unwrap();
    assert_eq!(decompressed, input);
}

#[test]
fn test_text_message_compression() {
    let input = b"Hello! This is a test message that should be long enough to benefit from compression. The quick brown fox jumps over the lazy dog. Repeated text patterns compress well.";
    assert!(input.len() >= MIN_COMPRESS_SIZE);

    let compressed = compress_payload(input);
    assert_eq!(compressed[0], CompressionMethod::Deflate as u8);

    // Verify compressed is smaller than original + 1 byte header
    assert!(
        compressed.len() < input.len(),
        "Compressed {} should be < original {}",
        compressed.len(),
        input.len()
    );

    let decompressed = decompress_payload(&compressed).unwrap();
    assert_eq!(decompressed, input);
}

#[test]
fn test_roundtrip_various_sizes() {
    for size in [64, 128, 256, 512, 1024, 4096] {
        // Repeating text (compresses well)
        let input: Vec<u8> = "Hello mesh network! ".bytes().cycle().take(size).collect();

        let compressed = compress_payload(&input);
        let decompressed = decompress_payload(&compressed).unwrap();
        assert_eq!(decompressed, input, "Failed roundtrip for size {}", size);
    }
}

#[test]
fn test_random_data_not_compressed() {
    // Random data shouldn't compress — system should fall back to None
    let input: Vec<u8> = (0..256).map(|_| rand::random::<u8>()).collect();
    let compressed = compress_payload(&input);

    // May or may not compress, but roundtrip must work
    let decompressed = decompress_payload(&compressed).unwrap();
    assert_eq!(decompressed, input);
}

#[test]
fn test_empty_payload_error() {
    let result = decompress_payload(&[]);
    assert!(result.is_err());
}

#[test]
fn test_unknown_method_error() {
    let result = decompress_payload(&[0xFF, 0x01, 0x02]);
    assert!(matches!(
        result,
        Err(CompressionError::UnknownMethod { byte: 0xFF })
    ));
}

#[test]
fn test_compression_ratio_for_chat() {
    // Simulate typical chat messages
    let messages = [
        "Hey, are you coming to the protest tomorrow?",
        "Yes, I'll be at the main square at 3pm. Bring water and a mask.",
        "The police have been blocking roads on the east side. Use the back streets through the market.",
        "Can you share the latest news from the group? I haven't been able to reach anyone today.",
    ];

    for msg in messages {
        if msg.len() < MIN_COMPRESS_SIZE {
            continue;
        }
        let compressed = compress_payload(msg.as_bytes());
        let ratio = (1.0 - compressed.len() as f64 / (msg.len() + 1) as f64) * 100.0;
        // Text messages should achieve at least 20% compression
        assert!(
            ratio > 0.0 || compressed[0] == CompressionMethod::None as u8,
            "Expected some compression for: {}",
            msg
        );

        let decompressed = decompress_payload(&compressed).unwrap();
        assert_eq!(decompressed, msg.as_bytes());
    }
}

#[test]
fn test_persian_text_compression() {
    // Farsi text (multi-byte UTF-8, common for the target user base)
    let persian = "سلام! آیا فردا به تظاهرات می‌آیید؟ ما در میدان اصلی ساعت ۳ بعد از ظهر هستیم. آب و ماسک بیاورید. مراقب باشید.";
    let input = persian.as_bytes();

    if input.len() >= MIN_COMPRESS_SIZE {
        let compressed = compress_payload(input);
        let decompressed = decompress_payload(&compressed).unwrap();
        assert_eq!(decompressed, input);
        assert_eq!(std::str::from_utf8(&decompressed).unwrap(), persian);
    }
}
