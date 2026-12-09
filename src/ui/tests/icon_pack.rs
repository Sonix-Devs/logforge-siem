use std::path::Path;

const SIZES: [u32; 8] = [16, 32, 48, 64, 128, 256, 512, 1024];

fn icon_dir() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/icon")
}

fn png_size(bytes: &[u8]) -> (u32, u32) {
    assert_eq!(&bytes[..8], b"\x89PNG\r\n\x1a\n", "not a png");
    let width = u32::from_be_bytes([bytes[16], bytes[17], bytes[18], bytes[19]]);
    let height = u32::from_be_bytes([bytes[20], bytes[21], bytes[22], bytes[23]]);
    (width, height)
}

#[test]
fn every_png_is_square_and_the_size_its_name_claims() {
    let dir = icon_dir();
    for size in SIZES {
        let path = dir.join(format!("icon-{size}.png"));
        let bytes = std::fs::read(&path).unwrap_or_else(|_| panic!("missing {}", path.display()));
        let (width, height) = png_size(&bytes);
        assert_eq!(width, size, "{} width", path.display());
        assert_eq!(height, size, "{} height", path.display());
    }
}

#[test]
fn the_sixteen_pixel_icon_carries_visible_pixels() {
    let dir = icon_dir();
    let bytes = std::fs::read(dir.join("icon-16.png")).expect("icon-16.png");
    let (width, height) = png_size(&bytes);
    assert!(width == 16 && height == 16);
    assert_eq!(bytes[24], 8, "icon-16.png bit depth");
    assert_eq!(bytes[25], 6, "icon-16.png colour type is RGBA");
    assert!(bytes.len() > 200, "the small icon is a stub");
}

#[test]
fn the_windows_icon_holds_all_six_sizes() {
    let dir = icon_dir();
    let bytes = std::fs::read(dir.join("logforge-siem.ico")).expect("logforge-siem.ico");
    let reserved = u16::from_le_bytes([bytes[0], bytes[1]]);
    let kind = u16::from_le_bytes([bytes[2], bytes[3]]);
    let count = u16::from_le_bytes([bytes[4], bytes[5]]);
    assert_eq!(reserved, 0, "icon directory reserved field");
    assert_eq!(kind, 1, "icon directory type");
    assert_eq!(count, 6, "six images are expected");
    let mut found = Vec::new();
    for index in 0..count as usize {
        let offset = 6 + index * 16;
        let width = if bytes[offset] == 0 {
            256
        } else {
            bytes[offset] as u32
        };
        found.push(width);
    }
    found.sort_unstable();
    assert_eq!(found, vec![16, 32, 48, 64, 128, 256]);
}

#[test]
fn the_mark_declares_its_view_box() {
    let dir = icon_dir();
    let svg = std::fs::read_to_string(dir.join("logforge-siem-mark.svg")).expect("mark svg");
    assert!(svg.contains("viewBox=\""), "the mark needs a view box");
    assert!(svg.contains("<path"), "the mark needs a path");
    assert_eq!(
        svg.matches("<path").count(),
        3,
        "the mark is three shapes"
    );
}

#[test]
fn the_full_icon_and_the_desktop_entry_are_present() {
    let dir = icon_dir();
    for name in ["logforge-siem.svg", "logforge-siem.icns"] {
        let path = dir.join(name);
        let bytes = std::fs::read(&path).unwrap_or_else(|_| panic!("missing {}", path.display()));
        assert!(!bytes.is_empty(), "{} is empty", path.display());
    }
    let desktop =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packaging/logforge-siem.desktop");
    let entry = std::fs::read_to_string(&desktop).expect("desktop entry");
    assert!(entry.contains("Icon=logforge-siem"), "desktop icon name");
    assert!(entry.contains("Exec=logforge gui"), "desktop exec line");
}

#[test]
fn the_social_preview_is_the_ratio_every_preview_slot_asks_for() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/brand/social-preview.png");
    let bytes = std::fs::read(&path).expect("social preview");
    let (width, height) = png_size(&bytes);
    assert_eq!((width, height), (1280, 640), "social preview size");
}
