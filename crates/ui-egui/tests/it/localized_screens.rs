//! Screens that stayed in English after switching the interface language: the AutoFilter menu,
//! the Solver dialog and the captions a new PivotTable writes into its cells.

use deskwerk_sheets_engine::Session;
use deskwerk_sheets_engine::core::{CellRef, ReportLanguage};
use deskwerk_sheets_ui_egui::i18n::Language;
use egui::{Event, Key, Modifiers, PointerButton};
use egui_kittest::kittest::Queryable as _;
use serde_json::json;

type Harness = egui_kittest::Harness<'static, deskwerk_sheets_ui_egui::SheetApp>;

fn key(h: &mut Harness, k: Key, m: Modifiers) {
    h.input_mut().events.push(Event::Key { key: k, physical_key: Some(k), pressed: true, repeat: false, modifiers: m });
    h.input_mut().events.push(Event::Key { key: k, physical_key: Some(k), pressed: false, repeat: false, modifiers: m });
    h.run_steps(2);
}

fn click(h: &mut Harness, label: &str) {
    let at = h.get_by_label(label).rect().center();
    h.input_mut().events.push(Event::PointerMoved(at));
    for pressed in [true, false] {
        h.input_mut().events.push(Event::PointerButton { pos: at, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE });
    }
    h.run_steps(2);
}

#[test]
fn the_filter_menu_follows_the_interface_language() {
    let de = Language::De;
    let mut session = Session::new();
    session.new_workbook();
    // A3 stays empty: the list offers "(Blanks)".
    session.execute("range.setValues", json!({"range": "A1", "values": [["Fruit"], ["Apple"]]})).unwrap();
    session.execute("range.setValues", json!({"range": "A4", "values": [["Cherry"]]})).unwrap();
    session.execute("data.filter", json!({"range": "A1:A4"})).unwrap();
    session.execute("selection.set", json!({"cell": "A1"})).unwrap();
    let mut h = crate::support::harness(session, 2);
    h.state_mut().run("app.language.set", json!({"language": "de"})).unwrap();
    h.run_steps(2);
    key(&mut h, Key::ArrowDown, Modifiers::ALT);
    assert!(h.state().grid.filter_menu.is_some(), "Alt+Down opens the filter menu");
    let sort = format!("↑  {}", de.tr("Sort Ascending"));
    for label in [sort.as_str(), de.tr("(Select All)"), de.tr("(Blanks)"), de.tr("Clear Filter"), de.tr("Apply")] {
        assert!(h.query_by_label(label).is_some(), "no {label:?} in the German filter menu");
    }
    for english in ["↑  Sort Ascending", "(Select All)", "(Blanks)", "Clear Filter", "Apply"] {
        assert!(h.query_by_label(english).is_none(), "{english:?} is untranslated");
    }
    // The translated "(Blanks)" still stands for the empty cells.
    click(&mut h, de.tr("(Blanks)"));
    click(&mut h, de.tr("Apply"));
    let sh = h.state().session.active().unwrap().wb.active().unwrap();
    assert_eq!((1..=3).map(|r| sh.is_row_hidden(r)).collect::<Vec<_>>(), [false, true, false], "only the blank row is hidden");
}

#[test]
fn the_solver_dialog_follows_the_interface_language() {
    let ru = Language::Ru;
    let mut h = crate::support::blank_harness(2);
    h.state_mut().run("app.language.set", json!({"language": "ru"})).unwrap();
    h.state_mut().open_dialog("solver", json!({}));
    h.run_steps(3);
    for english in
        ["Set Objective:", "By Changing Variable Cells:", "Subject to the Constraints:", "Make Unconstrained Variables Non-Negative", "Reset All"]
    {
        let shown = ru.tr(english);
        assert_ne!(shown, english, "the Russian catalog lacks {english:?}");
        assert!(h.query_by_label_contains(shown).is_some(), "no {shown:?} in the Russian Solver dialog");
        assert!(h.query_by_label_contains(english).is_none(), "{english:?} is untranslated");
    }
}

#[test]
fn a_new_pivot_table_writes_its_captions_in_the_interface_language() {
    let mut session = Session::new();
    session.new_workbook();
    session.execute("range.setValues", json!({"range": "A1", "values": [["Region", "Sales"], ["East", 1], ["West", 2]]})).unwrap();
    let mut h = crate::support::harness(session, 2);
    h.state_mut().run("app.language.set", json!({"language": "fr"})).unwrap();
    h.run_steps(2);
    assert_eq!(h.state().session.report_language(), ReportLanguage::Fr);
    h.state_mut()
        .run("insert.pivotTable", json!({"source": "Sheet1!$A$1:$B$3", "rows": ["Region"], "values": ["Sales"], "destination": "Sheet1!D1"}))
        .unwrap();
    let sh = h.state().session.active().unwrap().wb.active().unwrap();
    let text = |a: &str| sh.value(CellRef::parse(a).unwrap()).display();
    assert_eq!(text("D1"), "Étiquettes de lignes");
    assert_eq!(text("E1"), "Somme de Sales");
    assert_eq!(text("D4"), "Total général");
}
