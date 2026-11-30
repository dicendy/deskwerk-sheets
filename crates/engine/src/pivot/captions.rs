//! The captions a PivotTable report writes on its own, in the session's report language
//! ([`Workbook::report_language`]): Excel writes them in its interface language, so German Excel
//! heads a compact report "Zeilenbeschriftungen" and names a value field "Summe von Umsatz".
//! English is the reference, and the only language a session uses unless the front end sets one.

use deskwerk_sheets_core::ReportLanguage;

use super::{PivotFunc, items::func_caption};

/// The header over the row items of a compact report ("Row Labels").
pub fn row_labels(lang: ReportLanguage) -> &'static str {
    match lang {
        ReportLanguage::En => "Row Labels",
        ReportLanguage::De => "Zeilenbeschriftungen",
        ReportLanguage::Fr => "Étiquettes de lignes",
        ReportLanguage::Ru => "Названия строк",
    }
}

/// The header over the column items of a compact report ("Column Labels").
pub fn column_labels(lang: ReportLanguage) -> &'static str {
    match lang {
        ReportLanguage::En => "Column Labels",
        ReportLanguage::De => "Spaltenbeschriftungen",
        ReportLanguage::Fr => "Étiquettes de colonnes",
        ReportLanguage::Ru => "Названия столбцов",
    }
}

/// The grand total row and column ("Grand Total").
pub fn grand_total(lang: ReportLanguage) -> &'static str {
    match lang {
        ReportLanguage::En => "Grand Total",
        ReportLanguage::De => "Gesamtergebnis",
        ReportLanguage::Fr => "Total général",
        ReportLanguage::Ru => "Общий итог",
    }
}

/// The one total column of a report with its values on rows and no column field ("Total").
pub fn total(lang: ReportLanguage) -> &'static str {
    match lang {
        ReportLanguage::En | ReportLanguage::Fr => "Total",
        ReportLanguage::De => "Ergebnis",
        ReportLanguage::Ru => "Итог",
    }
}

/// The header of the Σ Values pseudo-field in an Outline or Tabular report ("Values").
pub fn values(lang: ReportLanguage) -> &'static str {
    match lang {
        ReportLanguage::En => "Values",
        ReportLanguage::De => "Werte",
        ReportLanguage::Fr => "Valeurs",
        ReportLanguage::Ru => "Значения",
    }
}

/// An item's subtotal ("East Total").
pub fn item_total(lang: ReportLanguage, item: &str) -> String {
    match lang {
        ReportLanguage::En => format!("{item} Total"),
        ReportLanguage::De => format!("{item} Ergebnis"),
        ReportLanguage::Fr => format!("Total {item}"),
        ReportLanguage::Ru => format!("{item} Итог"),
    }
}

/// The grand total of one value field when there are several ("Total Sum of Sales").
pub fn value_total(lang: ReportLanguage, value: &str) -> String {
    match lang {
        ReportLanguage::En => format!("Total {value}"),
        ReportLanguage::De => format!("{value} insgesamt"),
        ReportLanguage::Fr => format!("Total {value}"),
        ReportLanguage::Ru => format!("Итог {value}"),
    }
}

/// A value field's automatic caption ("Sum of Sales"), with the summary function's name in
/// `lang`. Count Numbers is captioned like Count, as Excel does.
pub fn value_name(lang: ReportLanguage, func: PivotFunc, field: &str) -> String {
    let (de, fr, ru) = match func {
        PivotFunc::Sum => ("Summe", "Somme", "Сумма"),
        PivotFunc::Count | PivotFunc::CountNumbers => ("Anzahl", "Nombre", "Количество"),
        PivotFunc::Average => ("Mittelwert", "Moyenne", "Среднее"),
        PivotFunc::Max => ("Max.", "Max", "Максимум"),
        PivotFunc::Min => ("Min.", "Min", "Минимум"),
        PivotFunc::Product => ("Produkt", "Produit", "Произведение"),
        PivotFunc::StdDev => ("StdAbw", "Ecartype", "Стандартное отклонение"),
        PivotFunc::StdDevP => ("StdAbwN", "Ecartypep", "Смещенное отклонение"),
        PivotFunc::Var => ("Varianz", "Var", "Дисперсия"),
        PivotFunc::VarP => ("VarianzN", "Varp", "Смещенная дисперсия"),
    };
    match lang {
        ReportLanguage::En => format!("{} of {field}", func_caption(func)),
        ReportLanguage::De => format!("{de} von {field}"),
        ReportLanguage::Fr => format!("{fr} de {field}"),
        ReportLanguage::Ru => format!("{ru} по полю {field}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn english_is_excels_wording() {
        let en = ReportLanguage::En;
        assert_eq!(
            (row_labels(en), column_labels(en), grand_total(en), total(en), values(en)),
            ("Row Labels", "Column Labels", "Grand Total", "Total", "Values")
        );
        assert_eq!(item_total(en, "East"), "East Total");
        assert_eq!(value_total(en, "Sum of Sales"), "Total Sum of Sales");
        assert_eq!(value_name(en, PivotFunc::Sum, "Sales"), "Sum of Sales");
        assert_eq!(value_name(en, PivotFunc::CountNumbers, "Sales"), "Count of Sales");
    }

    #[test]
    fn other_languages_follow_their_excel() {
        assert_eq!(value_name(ReportLanguage::De, PivotFunc::Sum, "Umsatz"), "Summe von Umsatz");
        assert_eq!(value_name(ReportLanguage::Fr, PivotFunc::Sum, "CA"), "Somme de CA");
        assert_eq!(value_name(ReportLanguage::Ru, PivotFunc::Sum, "Выручка"), "Сумма по полю Выручка");
        assert_eq!(grand_total(ReportLanguage::Fr), "Total général");
        assert_eq!(row_labels(ReportLanguage::Ru), "Названия строк");
        assert_eq!(item_total(ReportLanguage::Fr, "Est"), "Total Est");
        assert_eq!(item_total(ReportLanguage::De, "Ost"), "Ost Ergebnis");
    }
}
