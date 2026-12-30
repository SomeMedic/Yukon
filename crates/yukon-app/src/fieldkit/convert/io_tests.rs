use std::cell::Cell;
use std::fs;
use std::io::Write;
use std::path::Path;

use super::codec::Format;
use super::files::DownloadInput;
use serde_json::json;
use yukon_state::downloads::{Download, FileIdentity};

pub(super) fn item(path: &Path) -> Download {
    serde_json::from_value(json!({
        "id": "test:1",
        "path": path,
        "filename": path.file_name().unwrap().to_str().unwrap(),
        "state": "finished",
        "startTime": 10.,
    }))
    .unwrap()
}

pub(super) fn sample() -> (tempfile::TempDir, Download) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("Фото.png");
    image::RgbaImage::from_pixel(15, 11, image::Rgba([128, 40, 80, 255]))
        .save(&path)
        .unwrap();
    (dir, item(&path))
}

#[test]
fn copies_have_unique_names_and_keep_original_and_neighbors_intact() {
    let (dir, row) = sample();
    let bytes = fs::read(&row.path).unwrap();
    fs::write(dir.path().join("Фото.webp"), b"keep").unwrap();
    for index in 2..=3 {
        let saved = DownloadInput::from_download(&row)
            .unwrap()
            .save(Format::Png, Format::Webp, || true)
            .unwrap();
        assert_eq!(saved, (format!("Фото ({index}).webp"), 1));
        assert_eq!(
            image::image_dimensions(dir.path().join(saved.0)).unwrap(),
            (15, 11)
        );
    }
    assert_eq!(fs::read(&row.path).unwrap(), bytes);
    assert_eq!(fs::read(dir.path().join("Фото.webp")).unwrap(), b"keep");
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 4);
}

#[test]
fn replacement_and_in_place_changes_are_refused_before_publish() {
    for replace in [false, true] {
        let (dir, mut row) = sample();
        row.file = FileIdentity::of(&row.path);
        let source = DownloadInput::from_download(&row).unwrap();
        let signature = source.signature(&row).unwrap();
        let calls = Cell::new(0);
        let result = source.save(Format::Png, Format::Jpeg, || {
            calls.set(calls.get() + 1);
            if calls.get() == 3 {
                if replace {
                    fs::rename(&row.path, dir.path().join("old.png")).unwrap();
                }
                fs::write(&row.path, b"changed").unwrap();
            }
            true
        });
        assert!(result.is_err());
        assert_eq!(fs::read(&row.path).unwrap(), b"changed");
        assert!(DownloadInput::from_download(&row).is_err());
        row.file = None;
        assert_ne!(
            DownloadInput::from_download(&row)
                .unwrap()
                .signature(&row)
                .unwrap(),
            signature
        );
        assert_eq!(
            fs::read_dir(dir.path()).unwrap().count(),
            1 + usize::from(replace)
        );
    }
}

#[test]
fn stale_requests_never_leave_temporary_files_or_partial_copies() {
    for cancel_at in 1..=3 {
        let (dir, row) = sample();
        let calls = Cell::new(0);
        let result =
            DownloadInput::from_download(&row)
                .unwrap()
                .save(Format::Png, Format::Pdf, || {
                    calls.set(calls.get() + 1);
                    calls.get() < cancel_at
                });
        assert!(result.is_err());
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
        assert_eq!(image::image_dimensions(&row.path).unwrap(), (15, 11));
    }
}

#[test]
fn bad_size_unsupported_paths_and_wrong_content_are_rejected() {
    let (dir, mut row) = sample();
    let source = DownloadInput::from_download(&row).unwrap();
    assert!(source.save(Format::Webp, Format::Jpeg, || true).is_err());
    row.received = 5.;
    assert!(DownloadInput::from_download(&row).is_err());
    row.received = 0.;
    let large = fs::File::create(&row.path).unwrap();
    large.set_len(super::codec::MAX_BYTES + 1).unwrap();
    assert!(DownloadInput::from_download(&row).is_err());
    row.path = dir.path().to_str().unwrap().to_owned();
    assert!(DownloadInput::from_download(&row).is_err());
    row.path = "unrelated.png".to_owned();
    assert!(DownloadInput::from_download(&row).is_err());
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
}

#[cfg(unix)]
#[test]
fn symlink_inputs_fail_and_existing_output_links_are_never_followed() {
    use std::os::unix::fs::symlink;
    let (dir, row) = sample();
    let original = fs::read(&row.path).unwrap();
    let fake = dir.path().join("linked.png");
    symlink(&row.path, &fake).unwrap();
    assert!(DownloadInput::from_download(&item(&fake)).is_err());
    symlink(&row.path, dir.path().join("Фото.jpg")).unwrap();
    let (saved, _) = DownloadInput::from_download(&row)
        .unwrap()
        .save(Format::Png, Format::Jpeg, || true)
        .unwrap();
    assert_eq!(saved, "Фото (2).jpg");
    assert_eq!(fs::read(&row.path).unwrap(), original);
    assert!(dir.path().join("Фото.jpg").is_symlink());
}

fn pdf_with_pages(count: usize) -> Vec<u8> {
    let mut pdf = b"%PDF-1.4\n".to_vec();
    let kids = (0..count)
        .map(|p| format!("{} 0 R ", p + 3))
        .collect::<String>();
    let mut objects = vec![
        String::from("<< /Type /Catalog /Pages 2 0 R >>"),
        format!("<< /Type /Pages /Kids [{kids}] /Count {count} >>"),
    ];
    for p in 0..count {
        let rotation = if p % 2 == 0 { 0 } else { 90 };
        objects.push(format!("<< /Type /Page /Parent 2 0 R /Resources << >> /MediaBox [0 0 42 21] /Rotate {rotation} >>"));
    }
    let mut offsets = Vec::new();
    for (index, object) in objects.iter().enumerate() {
        offsets.push(pdf.len());
        writeln!(pdf, "{} 0 obj\n{object}\nendobj", index + 1).unwrap();
    }
    let xref = pdf.len();
    let size = offsets.len() + 1;
    writeln!(pdf, "xref\n0 {size}\n0000000000 65535 f ").unwrap();
    for offset in offsets {
        writeln!(pdf, "{offset:010} 00000 n ").unwrap();
    }
    writeln!(
        pdf,
        "trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF"
    )
    .unwrap();
    pdf
}

#[test]
fn pages_appear_together_in_order_or_not_at_all() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("report.pdf");
    let row = item(&path);
    let convert = || {
        DownloadInput::from_download(&row)
            .unwrap()
            .save(Format::Pdf, Format::Png, || true)
    };
    fs::write(&path, pdf_with_pages(65)).unwrap();
    assert!(convert().is_err());
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
    let bytes = pdf_with_pages(2);
    fs::write(&path, &bytes).unwrap();
    if !super::codec::PDF_INPUT {
        assert!(convert().is_err());
        return;
    }
    let step = Cell::new(0);
    assert!(
        DownloadInput::from_download(&row)
            .unwrap()
            .save(Format::Pdf, Format::Png, || {
                step.set(step.get() + 1);
                step.get() < 3
            })
            .is_err()
    );
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
    fs::create_dir(dir.path().join("report PNG")).unwrap();
    let (name, count) = convert().unwrap();
    assert_eq!(count, 2);
    assert_eq!(name, "report PNG (2)");
    let pages = dir.path().join(name);
    assert_eq!(
        image::image_dimensions(pages.join("001.png")).unwrap(),
        (84, 42)
    );
    assert_eq!(
        image::image_dimensions(pages.join("002.png")).unwrap(),
        (42, 84)
    );
    assert_eq!(fs::read(path).unwrap(), bytes);
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 3);
}
