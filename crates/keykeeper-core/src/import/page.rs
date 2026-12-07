//! Keys the browser extension read off a store's page (a Green Man Gaming order, a Fanatical
//! bundle, ...), turned into a [`Table`] so they go through the import wizard like a paste.

use serde::Deserialize;

use super::{Field, Table, TableKind};
use crate::links;

/// More than any one page shows; keeps a confused page from flooding the wizard.
pub const MAX_KEYS: usize = 1000;

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct PageKey {
    pub name: String,
    pub key: String,
    #[serde(default)]
    pub platform: Option<String>,
    #[serde(default)]
    pub bundle: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct PageKeys {
    /// The page the keys were on.
    pub url: String,
    /// The store's name, when the extension knows it.
    #[serde(default)]
    pub source: Option<String>,
    pub keys: Vec<PageKey>,
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum PageKeysError {
    #[error("That doesn't look like a list of keys")]
    Invalid,
    #[error("No keys on this page. Reveal them on the page first")]
    Empty,
}

impl PageKeys {
    pub fn parse(json: &[u8]) -> Result<PageKeys, PageKeysError> {
        let p: PageKeys = serde_json::from_slice(json).map_err(|_| PageKeysError::Invalid)?;
        if links::host(&p.url).is_none() || p.keys.len() > MAX_KEYS {
            return Err(PageKeysError::Invalid);
        }
        if p.keys.iter().all(|k| k.key.trim().is_empty()) {
            return Err(PageKeysError::Empty);
        }
        Ok(p)
    }

    /// The store's name, or the page's host without `www.`.
    pub fn source(&self) -> String {
        self.source
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .or_else(|| links::host(&self.url).map(|h| h.trim_start_matches("www.").to_string()))
            .unwrap_or_default()
    }

    /// One row per key, every column already mapped.
    pub fn to_table(&self) -> Table {
        let source = self.source();
        let opt = |s: &Option<String>| s.as_deref().unwrap_or("").trim().to_string();
        let rows: Vec<Vec<String>> = self
            .keys
            .iter()
            .map(|k| {
                vec![
                    k.name.trim().to_string(),
                    k.key.trim().to_string(),
                    opt(&k.platform),
                    opt(&k.bundle),
                    source.clone(),
                    self.url.clone(),
                ]
            })
            .collect();
        let mapping = [
            Field::GameName,
            Field::Key,
            Field::Platform,
            Field::Bundle,
            Field::Source,
            Field::KeyUrl,
        ];
        Table {
            headers: mapping.iter().map(|f| f.label().to_string()).collect(),
            has_header: true,
            lines: (1..=rows.len()).collect(),
            rows,
            kind: TableKind::Delimited(b'\t'),
            mapping: mapping.into_iter().map(Some).collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::VaultData;
    use crate::import::{ImportOptions, RowOutcome, preview};
    use crate::model::{DateFormat, Platform};
    use crate::repo::Repo;

    const GMG: &str = r#"{
        "url": "https://www.greenmangaming.com/account/my-games/",
        "source": "Green Man Gaming",
        "keys": [
            {"name": "Frozen Synapse Prime", "key": "PIB3F-M5CHZ-9FL3X", "platform": "Steam",
             "bundle": "GamesAid 50 Game Charity Bundle 2018"},
            {"name": " Puzzle Chronicles ", "key": "IJ793-3I6IP-IQIP4"}
        ]
    }"#;

    #[test]
    fn parses_and_checks_what_the_extension_sent() {
        let p = PageKeys::parse(GMG.as_bytes()).unwrap();
        assert_eq!(p.keys.len(), 2);
        assert_eq!(p.source(), "Green Man Gaming");

        let bad = |json: &str| PageKeys::parse(json.as_bytes()).unwrap_err();
        assert_eq!(bad("nope"), PageKeysError::Invalid);
        assert_eq!(
            bad(r#"{"url": "file:///x", "keys": [{"name": "A", "key": "K"}]}"#),
            PageKeysError::Invalid
        );
        assert_eq!(
            bad(r#"{"url": "https://a.com/", "keys": []}"#),
            PageKeysError::Empty
        );
        assert_eq!(
            bad(r#"{"url": "https://a.com/", "keys": [{"name": "A", "key": " "}]}"#),
            PageKeysError::Empty
        );
        let many = format!(
            r#"{{"url": "https://a.com/", "keys": [{}]}}"#,
            vec![r#"{"name": "A", "key": "K"}"#; MAX_KEYS + 1].join(",")
        );
        assert_eq!(bad(&many), PageKeysError::Invalid);
    }

    #[test]
    fn source_falls_back_to_the_host() {
        let p = PageKeys::parse(
            br#"{"url": "https://www.fanatical.com/en/orders/1", "source": " ", "keys": [{"name": "A", "key": "K"}]}"#,
        )
        .unwrap();
        assert_eq!(p.source(), "fanatical.com");
    }

    #[test]
    fn previews_like_any_other_import() {
        let p = PageKeys::parse(GMG.as_bytes()).unwrap();
        let table = p.to_table();
        assert_eq!(table.headers[0], "Game name");
        let preview = preview(
            &table,
            &ImportOptions::new(DateFormat::default()),
            &Repo::new(VaultData::default()),
        );
        assert_eq!(preview.new_count(), 2);
        let keys: Vec<_> = preview
            .rows
            .iter()
            .map(|r| r.key.clone().unwrap())
            .collect();
        assert_eq!(keys[0].game_name, "Frozen Synapse Prime");
        assert_eq!(
            keys[0].bundle.as_deref(),
            Some("GamesAid 50 Game Charity Bundle 2018")
        );
        assert_eq!(keys[0].source.as_deref(), Some("Green Man Gaming"));
        assert_eq!(
            keys[0].key_url.as_deref(),
            Some("https://www.greenmangaming.com/account/my-games/")
        );
        assert_eq!(keys[1].game_name, "Puzzle Chronicles");
        assert_eq!(keys[1].platform, Platform::Steam);
        assert_eq!(keys[1].bundle, None);
        assert!(preview.rows.iter().all(|r| r.outcome == RowOutcome::New));
    }
}
