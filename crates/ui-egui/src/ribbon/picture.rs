//! The Picture Format tab, shown while a floating picture is selected: Adjust (background,
//! corrections, colour, transparency, reset), Picture Styles (styles, border, effects),
//! Accessibility (alt text), Arrange (stacking order, Selection Pane) and Size (crop, height and
//! width).

use deskwerk_sheets_engine::core::Locale;
use serde_json::Value as Json;

use super::controls::{act, menu_items, sep, theme_colors};
use super::{Icon, SheetApp, Tokens, Ui, big_button, color_palette, json, small_button, vec2};

/// The tab's name, as Excel calls it.
pub(super) const TAB: &str = "Picture Format";

/// Screen pixels (96 dpi) per centimetre: the Size group reads in centimetres, as Excel does
/// with metric units.
const PX_PER_CM: f32 = 96.0 / 2.54;

/// Transparency presets (percent), as in Excel's Transparency gallery.
const TRANSPARENCY: [(&str, u8); 7] = [("0%", 0), ("15%", 15), ("30%", 30), ("50%", 50), ("65%", 65), ("80%", 80), ("95%", 95)];

/// Outline weights in points, as in Excel's Weight menu.
const WEIGHTS: [(&str, f32); 9] =
    [("0.25", 0.25), ("0.5", 0.5), ("0.75", 0.75), ("1", 1.0), ("1.5", 1.5), ("2.25", 2.25), ("3", 3.0), ("4.5", 4.5), ("6", 6.0)];

/// Crop › Aspect Ratio presets: (label, width : height).
const ASPECTS: [(&str, f32); 4] = [("Square 1:1", 1.0), ("Landscape 4:3", 4.0 / 3.0), ("Landscape 16:9", 16.0 / 9.0), ("Portrait 3:4", 0.75)];

/// What the tab shows of the selected picture, read before any command runs.
struct Shown {
    id: u32,
    remove_background: bool,
    alt: String,
    width: f32,
    height: f32,
    crop: [f32; 4],
}

fn shown(app: &SheetApp) -> Option<Shown> {
    let id = app.selected_picture()?;
    let sh = app.session.active()?.wb.active()?;
    let img = sh.images.iter().find(|i| i.id == id)?;
    Some(Shown {
        id,
        remove_background: img.format.remove_background,
        alt: img.alt.clone(),
        width: img.anchor.width,
        height: img.anchor.height,
        crop: img.format.crop,
    })
}

/// Draws the Picture Format tab.
pub(super) fn picture_format(app: &mut SheetApp, ui: &mut Ui) {
    let Some(p) = shown(app) else { return };
    adjust(app, ui, &p);
    sep(ui);
    styles(app, ui, p.id);
    sep(ui);
    alt_text(app, ui, &p);
    sep(ui);
    arrange(app, ui, p.id);
    sep(ui);
    size(app, ui, &p);
}

fn adjust(app: &mut SheetApp, ui: &mut Ui, p: &Shown) {
    let id = p.id;
    if big_button(ui, Icon::RemoveBackground, "Remove\nBackground", "Remove Background", false).clicked() {
        act(app, "picture.removeBackground", json!({"id": id, "on": !p.remove_background}));
    }
    let corrections = big_button(ui, Icon::Corrections, "Corrections", "Corrections", true);
    egui::Popup::menu(&corrections).show(|ui| {
        let c = "picture.corrections";
        menu_items(
            app,
            ui,
            &[
                ("Sharpen: 50%", c, json!({"id": id, "sharpness": 50})),
                ("Soften: 50%", c, json!({"id": id, "sharpness": -50})),
                ("-", "", json!(null)),
                ("Brightness: +20%", c, json!({"id": id, "brightness": 20})),
                ("Brightness: -20%", c, json!({"id": id, "brightness": -20})),
                ("Contrast: +20%", c, json!({"id": id, "contrast": 20})),
                ("Contrast: -20%", c, json!({"id": id, "contrast": -20})),
                ("-", "", json!(null)),
                ("Reset Corrections", c, json!({"id": id, "brightness": 0, "contrast": 0, "sharpness": 0})),
            ],
        );
    });
    let color = big_button(ui, Icon::PictureColor, "Color", "Color", true);
    egui::Popup::menu(&color).show(|ui| {
        let c = "picture.color";
        menu_items(
            app,
            ui,
            &[
                ("No Recolor", c, json!({"id": id, "recolor": "none"})),
                ("Grayscale", c, json!({"id": id, "recolor": "grayscale"})),
                ("Sepia", c, json!({"id": id, "recolor": "sepia"})),
                ("Washout", c, json!({"id": id, "recolor": "washout"})),
                ("Black and White", c, json!({"id": id, "recolor": "blackAndWhite"})),
                ("-", "", json!(null)),
                ("Saturation: 0%", c, json!({"id": id, "saturation": 0})),
                ("Saturation: 100%", c, json!({"id": id, "saturation": 100})),
                ("Saturation: 200%", c, json!({"id": id, "saturation": 200})),
            ],
        );
    });
    let transparency = big_button(ui, Icon::Transparency, "Transparency", "Transparency", true);
    egui::Popup::menu(&transparency).show(|ui| {
        let items: Vec<(&str, &str, Json)> =
            TRANSPARENCY.iter().map(|(label, v)| (*label, "picture.transparency", json!({"id": id, "value": v}))).collect();
        menu_items(app, ui, &items);
    });
    let reset = big_button(ui, Icon::ResetPicture, "Reset\nPicture", "Reset Picture", true);
    egui::Popup::menu(&reset).show(|ui| {
        menu_items(
            app,
            ui,
            &[("Reset Picture", "picture.reset", json!({"id": id})), ("Reset Picture & Size", "picture.reset", json!({"id": id, "size": true}))],
        );
    });
}

fn styles(app: &mut SheetApp, ui: &mut Ui, id: u32) {
    let styles = big_button(ui, Icon::PictureStyles, "Picture\nStyles", "Picture Styles", true);
    egui::Popup::menu(&styles).show(|ui| {
        let c = "picture.style";
        menu_items(
            app,
            ui,
            &[
                ("Simple Frame, White", c, json!({"id": id, "style": "simpleFrameWhite"})),
                ("Simple Frame, Black", c, json!({"id": id, "style": "simpleFrameBlack"})),
                ("Thick Matte, Black", c, json!({"id": id, "style": "thickMatteBlack"})),
                ("Drop Shadow Rectangle", c, json!({"id": id, "style": "dropShadow"})),
                ("-", "", json!(null)),
                ("No Style", c, json!({"id": id, "style": "none"})),
            ],
        );
    });
    ui.vertical(|ui| {
        let border = small_button(ui, Icon::PictureBorder, "Picture Border", "Picture Border", true);
        egui::Popup::menu(&border).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| border_menu(app, ui, id));
        let effects = small_button(ui, Icon::PictureEffects, "Picture Effects", "Picture Effects", true);
        egui::Popup::menu(&effects).show(|ui| {
            menu_items(
                app,
                ui,
                &[
                    ("Shadow", "picture.effects", json!({"id": id, "shadow": true})),
                    ("No Shadow", "picture.effects", json!({"id": id, "shadow": false})),
                ],
            );
        });
    });
}

/// Picture Border: the colour palette (with No Outline), then the weights.
fn border_menu(app: &mut SheetApp, ui: &mut Ui, id: u32) {
    let lang = app.ui.language;
    if let Some(c) = color_palette(ui, &theme_colors(app), lang.tr("No Outline")) {
        act(app, "picture.border", json!({"id": id, "color": c}));
        ui.close();
    }
    ui.separator();
    ui.label(lang.tr("Weight"));
    let comma = matches!(lang.number_locale(), Locale::De | Locale::Fr);
    for (label, w) in WEIGHTS {
        let number = if comma { label.replace('.', ",") } else { label.to_string() };
        if ui.button(format!("{number} {}", lang.tr("pt"))).clicked() {
            act(app, "picture.border", json!({"id": id, "width": w}));
            ui.close();
        }
    }
}

fn alt_text(app: &mut SheetApp, ui: &mut Ui, p: &Shown) {
    let resp = big_button(ui, Icon::AltText, "Alt\nText", "Alt Text", false);
    egui::Popup::menu(&resp).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
        ui.label(app.ui.language.tr("Describe this picture for people who can't see it"));
        let field = egui::Id::unique(("deskwerk-sheets.picture_alt", p.id));
        if let Some(text) = crate::widgets::committed_text(ui, field, &p.alt, Some(260.0))
            && text != p.alt
        {
            act(app, "picture.altText", json!({"id": p.id, "text": text}));
        }
    });
}

fn arrange(app: &mut SheetApp, ui: &mut Ui, id: u32) {
    ui.vertical(|ui| {
        if small_button(ui, Icon::BringForward, "Bring Forward", "Bring Forward", false).clicked() {
            act(app, "arrange.bringForward", json!({"kind": "image", "id": id}));
        }
        if small_button(ui, Icon::SendBackward, "Send Backward", "Send Backward", false).clicked() {
            act(app, "arrange.sendBackward", json!({"kind": "image", "id": id}));
        }
        if small_button(ui, Icon::SelectionPane, "Selection Pane", "Selection Pane", false).clicked() {
            app.grid.pane = Some("selection".into());
        }
    });
}

/// Crop shares that keep the largest centred part of a `w` × `h` picture (uncropped size) with
/// the width : height `ratio`.
fn aspect_crop(id: u32, w: f32, h: f32, ratio: f32) -> Json {
    let (w, h) = (w.max(1.0), h.max(1.0));
    let (keep_w, keep_h) = if w / h > ratio { (h * ratio / w, 1.0) } else { (1.0, w / ratio / h) };
    let (x, y) = ((1.0 - keep_w) / 2.0, (1.0 - keep_h) / 2.0);
    json!({"id": id, "left": x, "right": x, "top": y, "bottom": y})
}

fn size(app: &mut SheetApp, ui: &mut Ui, p: &Shown) {
    let id = p.id;
    let crop = big_button(ui, Icon::Crop, "Crop", "Crop", true);
    let visible_w = (1.0 - p.crop[0] - p.crop[2]).max(0.05);
    let visible_h = (1.0 - p.crop[1] - p.crop[3]).max(0.05);
    let (full_w, full_h) = (p.width / visible_w, p.height / visible_h);
    egui::Popup::menu(&crop).show(|ui| {
        let mut items: Vec<(&str, &str, Json)> =
            ASPECTS.iter().map(|(label, ratio)| (*label, "picture.crop", aspect_crop(id, full_w, full_h, *ratio))).collect();
        items.push(("-", "", json!(null)));
        items.push(("Remove Crop", "picture.crop", json!({"id": id, "left": 0, "top": 0, "right": 0, "bottom": 0})));
        menu_items(app, ui, &items);
    });
    ui.vertical(|ui| {
        ui.add_space(8.0);
        dimension(app, ui, id, (Icon::PictureHeight, "Height", "height"), p.height);
        dimension(app, ui, id, (Icon::PictureWidth, "Width", "width"), p.width);
    });
}

/// One Size field: an icon, then the size in centimetres; a typed number resizes the picture
/// (the other side follows, as with Lock aspect ratio).
fn dimension(app: &mut SheetApp, ui: &mut Ui, id: u32, (icon, label, key): (Icon, &str, &str), px: f32) {
    let lang = app.ui.language;
    let comma = matches!(lang.number_locale(), Locale::De | Locale::Fr);
    ui.horizontal(|ui| {
        let (r, resp) = ui.allocate_exact_size(vec2(18.0, 20.0), egui::Sense::hover());
        crate::icons::paint(ui.painter(), r.shrink(1.0), icon, Tokens::get(ui.ctx()).text);
        let _ = resp.on_hover_text(lang.tr(label));
        let number = format!("{:.2}", px / PX_PER_CM);
        let current = format!("{} {}", if comma { number.replace('.', ",") } else { number }, lang.tr("cm"));
        let field = egui::Id::unique(("deskwerk-sheets.picture_size", id, key));
        if let Some(text) = crate::widgets::committed_text(ui, field, &current, Some(72.0))
            && text != current
            && let Some(cm) = parse_cm(&text)
        {
            act(app, "picture.size", json!({"id": id, key: cm * PX_PER_CM}));
        }
    });
}

/// A typed size in centimetres ("5,3 cm", "5.3"), `None` unless it is a positive number.
fn parse_cm(text: &str) -> Option<f32> {
    let number: String = text.chars().filter(|c| c.is_ascii_digit() || matches!(*c, '.' | ',')).collect();
    number.replace(',', ".").parse::<f32>().ok().filter(|v| *v > 0.0 && v.is_finite())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typed_sizes_read_with_either_decimal_mark() {
        assert_eq!(parse_cm("5,5 cm"), Some(5.5));
        assert_eq!(parse_cm("2.25"), Some(2.25));
        assert_eq!(parse_cm("cm"), None);
        assert_eq!(parse_cm("0"), None);
    }

    #[test]
    fn aspect_crops_keep_the_centre() {
        let p = aspect_crop(1, 200.0, 100.0, 1.0);
        assert_eq!(p["left"], json!(0.25));
        assert_eq!(p["right"], json!(0.25));
        assert_eq!(p["top"], json!(0.0));
        let p = aspect_crop(1, 100.0, 100.0, 2.0);
        assert_eq!(p["top"], json!(0.25));
        assert_eq!(p["left"], json!(0.0));
    }
}
