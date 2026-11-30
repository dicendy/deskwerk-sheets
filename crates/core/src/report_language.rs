//! Report language: the language of the text the engine writes into a workbook on its own, such
//! as PivotTable captions ("Row Labels", "Grand Total", "Sum of Sales").
//!
//! Excel writes those captions in its interface language, so a German Excel lays a new PivotTable
//! out under "Zeilenbeschriftungen" and names its value field "Summe von Umsatz". Like
//! [`crate::Locale`] it is a session setting that the front end sets from its interface language
//! and that no workbook stores. English is the default and the reference.

use serde::{Deserialize, Serialize};

/// The languages the engine writes report text in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ReportLanguage {
    #[default]
    En,
    De,
    Fr,
    Ru,
}

impl ReportLanguage {
    /// Every report language, English first.
    pub const ALL: [ReportLanguage; 4] = [ReportLanguage::En, ReportLanguage::De, ReportLanguage::Fr, ReportLanguage::Ru];

    /// The language's tag: `"en"`, `"de"`, `"fr"` or `"ru"`.
    pub const fn tag(self) -> &'static str {
        match self {
            ReportLanguage::En => "en",
            ReportLanguage::De => "de",
            ReportLanguage::Fr => "fr",
            ReportLanguage::Ru => "ru",
        }
    }

    /// The language of a BCP 47-ish tag (`"de-AT"`, `"ru_RU"`); `None` for any other language.
    pub fn from_tag(tag: &str) -> Option<Self> {
        let lang = tag.trim().split(['-', '_']).next().unwrap_or_default();
        ReportLanguage::ALL.into_iter().find(|l| lang.eq_ignore_ascii_case(l.tag()))
    }
}

#[cfg(test)]
mod tests {
    use super::ReportLanguage;

    #[test]
    fn tags_round_trip() {
        for l in ReportLanguage::ALL {
            assert_eq!(ReportLanguage::from_tag(l.tag()), Some(l));
        }
        assert_eq!(ReportLanguage::from_tag("ru-RU"), Some(ReportLanguage::Ru));
        assert_eq!(ReportLanguage::from_tag("de_AT"), Some(ReportLanguage::De));
        assert_eq!(ReportLanguage::from_tag("ja"), None);
        assert_eq!(ReportLanguage::default(), ReportLanguage::En);
    }
}
