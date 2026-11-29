use super::*;

/// A 4×4 picture: a white frame round a red, green, blue and grey middle.
fn png() -> Vec<u8> {
    let img = RgbaImage::from_fn(4, 4, |x, y| match (x, y) {
        (1, 1) => image::Rgba([200, 0, 0, 255]),
        (2, 1) => image::Rgba([0, 200, 0, 255]),
        (1, 2) => image::Rgba([0, 0, 200, 255]),
        (2, 2) => image::Rgba([90, 90, 90, 255]),
        _ => image::Rgba([255, 255, 255, 255]),
    });
    let mut out = Vec::new();
    image::DynamicImage::ImageRgba8(img).write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Png).unwrap();
    out
}

fn with_picture() -> (Session, u32) {
    let mut s = Session::new();
    s.new_workbook();
    let r = s.execute("insert.picture", json!({"base64": crate::io::base64_encode(&png()), "at": "B2"})).unwrap();
    let id = r["image"].as_u64().unwrap() as u32;
    (s, id)
}

fn image(s: &Session, id: u32) -> Image {
    s.doc().unwrap().wb.active().unwrap().images.iter().find(|i| i.id == id).unwrap().clone()
}

fn pixels(img: &Image) -> RgbaImage {
    image::load_from_memory(&img.data).unwrap().to_rgba8()
}

#[test]
fn every_picture_format_command_runs_on_the_selected_picture() {
    let (mut s, id) = with_picture();
    let calls = [
        ("picture.removeBackground", json!({"id": id})),
        ("picture.corrections", json!({"id": id, "brightness": 20, "contrast": -10, "sharpness": 25})),
        ("picture.color", json!({"id": id, "recolor": "sepia", "saturation": 150})),
        ("picture.transparency", json!({"id": id, "value": 30})),
        ("picture.style", json!({"id": id, "style": "simpleFrameBlack"})),
        ("picture.border", json!({"id": id, "color": "#FF0000", "width": 3})),
        ("picture.effects", json!({"id": id, "shadow": true})),
        ("picture.altText", json!({"id": id, "text": "Logo"})),
        ("picture.crop", json!({"id": id, "left": 0.25})),
        ("picture.size", json!({"id": id, "width": 120})),
        ("picture.reset", json!({"id": id})),
    ];
    for (cmd, p) in calls {
        let r = s.execute(cmd, p).unwrap_or_else(|e| panic!("`{cmd}`: {e}"));
        assert_eq!(r["image"], json!(id), "`{cmd}`");
    }
    // Reset drops the format but keeps the alt text.
    let img = image(&s, id);
    assert_eq!(img.format, PictureFormat::default());
    assert_eq!(img.alt, "Logo");
    assert_eq!(img.data.as_slice(), png().as_slice());
}

#[test]
fn adjustments_bake_from_the_original_and_reset_brings_it_back() {
    let (mut s, id) = with_picture();
    let before = image(&s, id);
    s.execute("picture.color", json!({"id": id, "recolor": "grayscale"})).unwrap();
    let grey = image(&s, id);
    assert_eq!(grey.mime, "image/png");
    assert_eq!(grey.format.original.as_deref(), Some(&*before.data));
    let px = pixels(&grey);
    assert!(px.pixels().all(|p| p.0[0] == p.0[1] && p.0[1] == p.0[2]), "grayscale leaves no colour");
    // A second adjustment starts from the original, not from the grey copy.
    s.execute("picture.color", json!({"id": id, "recolor": "none"})).unwrap();
    s.execute("picture.transparency", json!({"id": id, "value": 50})).unwrap();
    let half = pixels(&image(&s, id));
    assert_eq!(half.get_pixel(1, 1).0, [200, 0, 0, 128]);
    s.execute("picture.transparency", json!({"id": id, "value": 0})).unwrap();
    let back = image(&s, id);
    assert_eq!(back.data, before.data);
    assert_eq!(back.format, PictureFormat::default());
}

#[test]
fn remove_background_clears_the_edge_colour_only() {
    let (mut s, id) = with_picture();
    s.execute("picture.removeBackground", json!({"id": id})).unwrap();
    let px = pixels(&image(&s, id));
    assert_eq!(px.get_pixel(0, 0).0[3], 0);
    assert_eq!(px.get_pixel(3, 2).0[3], 0);
    assert_eq!(px.get_pixel(1, 1).0, [200, 0, 0, 255]);
    s.execute("picture.removeBackground", json!({"id": id, "on": false})).unwrap();
    assert!(image(&s, id).format.original.is_none());
}

#[test]
fn crop_shrinks_the_frame_and_the_pixels() {
    let (mut s, id) = with_picture();
    let a = image(&s, id).anchor;
    s.execute("picture.crop", json!({"id": id, "left": 0.25, "right": 0.25, "top": 0.5})).unwrap();
    let img = image(&s, id);
    assert!((img.anchor.width - a.width * 0.5).abs() < 0.01);
    assert!((img.anchor.height - a.height * 0.5).abs() < 0.01);
    assert_eq!(pixels(&img).dimensions(), (2, 2));
    assert!(s.execute("picture.crop", json!({"id": id, "left": 0.9, "right": 0.9})).is_err());
    // Reset without `size` gives the frame back the share the crop took.
    s.execute("picture.reset", json!({"id": id})).unwrap();
    let back = image(&s, id).anchor;
    assert!((back.width - a.width).abs() < 0.01 && (back.height - a.height).abs() < 0.01);
}

#[test]
fn size_keeps_the_aspect_unless_told_not_to() {
    let (mut s, id) = with_picture();
    s.execute("picture.size", json!({"id": id, "height": 50})).unwrap();
    let a = image(&s, id).anchor;
    assert_eq!((a.width, a.height), (50.0, 50.0));
    s.execute("picture.size", json!({"id": id, "width": 80, "lockAspect": false})).unwrap();
    let a = image(&s, id).anchor;
    assert_eq!((a.width, a.height), (80.0, 50.0));
    s.execute("picture.reset", json!({"id": id, "size": true})).unwrap();
    let a = image(&s, id).anchor;
    assert_eq!((a.width, a.height), (4.0, 4.0));
}

#[test]
fn styles_border_and_effects_set_the_frame() {
    let (mut s, id) = with_picture();
    s.execute("picture.style", json!({"id": id, "style": "simpleFrameWhite"})).unwrap();
    let f = image(&s, id).format;
    assert_eq!(f.border, Some(PictureBorder { color: Color::Rgb(0xFFFFFF), width: 7.0 }));
    assert!(f.shadow);
    assert!(f.original.is_none(), "a frame doesn't touch the pixels");
    s.execute("picture.effects", json!({"id": id})).unwrap();
    assert!(!image(&s, id).format.shadow);
    s.execute("picture.border", json!({"id": id, "color": "none"})).unwrap();
    assert_eq!(image(&s, id).format.border, None);
    s.execute("picture.border", json!({"id": id, "width": 2})).unwrap();
    assert_eq!(image(&s, id).format.border, Some(PictureBorder { color: Color::Rgb(0), width: 2.0 }));
    assert!(s.execute("picture.style", json!({"id": id, "style": "bogus"})).is_err());
}

#[test]
fn picture_format_is_one_undo_step_and_refused_when_protected() {
    let (mut s, id) = with_picture();
    let before = image(&s, id);
    s.execute("picture.corrections", json!({"id": id, "brightness": 40})).unwrap();
    assert_ne!(image(&s, id), before);
    s.execute("edit.undo", json!({})).unwrap();
    assert_eq!(image(&s, id), before);
    s.execute("edit.redo", json!({})).unwrap();
    assert_eq!(image(&s, id).format.brightness, 40);
    assert!(s.execute("picture.altText", json!({"id": id + 100, "text": "x"})).is_err());
    s.execute("review.protectSheet", json!({})).unwrap();
    assert!(s.execute("picture.altText", json!({"id": id, "text": "x"})).is_err());
}
