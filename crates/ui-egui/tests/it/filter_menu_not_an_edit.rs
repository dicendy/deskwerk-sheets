//! Opening a table's filter menu installs the table's AutoFilter on demand; that is not an edit:
//! a saved workbook stays clean and Undo has nothing new to take back.

use deskwerk_sheets_engine::Session;
use deskwerk_sheets_ui_egui::SheetApp;
use egui::{Event, Key, Modifiers};
use serde_json::json;

#[test]
fn opening_a_table_filter_menu_keeps_a_saved_workbook_clean() {
    let mut session = Session::new();
    session.new_workbook();
    session.execute("range.setValues", json!({"range": "A1", "values": [["Fruit", "Qty"], ["Apple", 1], ["Pear", 2]]})).unwrap();
    session.execute("insert.table", json!({"range": "A1:B3", "header": true})).unwrap();
    session.execute("selection.set", json!({"cell": "A1"})).unwrap();
    // As if just saved or opened from a file.
    let d = session.active_mut().unwrap();
    d.saved = d.wb.clone();
    d.undo.clear();
    let mut h = crate::common::builder().with_size(egui::vec2(1200.0, 800.0)).build_ui_state(
        |ui, app: &mut SheetApp| {
            app.logic(ui.ctx());
            app.ui(ui);
        },
        crate::common::app(session),
    );
    h.run_steps(4);
    let k = Key::ArrowDown;
    h.input_mut().events.push(Event::Key { key: k, physical_key: Some(k), pressed: true, repeat: false, modifiers: Modifiers::ALT });
    h.input_mut().events.push(Event::Key { key: k, physical_key: Some(k), pressed: false, repeat: false, modifiers: Modifiers::ALT });
    h.run_steps(3);
    assert!(h.state().grid.filter_menu.is_some(), "Alt+Down opens the filter menu");
    let d = h.state().session.active().unwrap();
    assert!(!d.is_dirty(), "opening the menu must not mark the workbook as changed");
    assert!(d.undo.is_empty(), "opening the menu leaves no undo step");
}
