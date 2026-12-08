use super::*;

#[test]
fn display_aperture_keeps_complete_chroma_pairs() {
    let mut aperture = MFVideoArea::default();
    aperture.OffsetX.value = 2;
    aperture.OffsetY.value = 2;
    aperture.Area.cx = 3;
    aperture.Area.cy = 3;
    assert_eq!(nv12_crop((8, 8), Some(aperture)), (2, 2, 2, 2));

    aperture.Area.cx = 1;
    assert_eq!(nv12_crop((8, 8), Some(aperture)), (2, 2, 2, 2));
    aperture.OffsetX.value = 8;
    assert_eq!(nv12_crop((9, 8), Some(aperture)), (0, 0, 8, 8));
}

#[test]
fn copies_a_cropped_picture_with_padded_rows() {
    let picture = Picture {
        coded: (4, 8),
        crop: (2, 2, 2, 2),
        natural: (2, 2),
        format: Format::Nv12Video,
        color: ColorInfo { matrix: Matrix::Bt601, transfer: Transfer::Bt709 },
        orient: Orient::UP,
        frame: 1.0 / 30.0,
    };
    let bytes: Vec<u8> = (0..48).collect();
    let start = bytes.as_ptr();
    let scan = start.wrapping_add(4);
    // SAFETY: the backing vector stays alive and all 48 bytes are initialized.
    let frame = unsafe { copy_nv12(scan, start, bytes.len(), 8, &picture) }.unwrap();
    assert_eq!((frame.width, frame.height), (2, 2));
    assert_eq!(frame.planes, [vec![22, 23, 30, 31], vec![46, 47]]);
}
