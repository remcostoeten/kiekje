use std::sync::LazyLock;

use toml::{Table, Value};

use super::{Config, Folder};
use crate::shortcuts::{ShortcutAction, Slot, Trigger};

static KNOWN: LazyLock<Table> = LazyLock::new(known);

fn known() -> Table {
    let mut config = Config::default();
    config.storage.folder = Folder::parse("/".into(), "/".as_ref()).ok();
    if let Ok(trigger) = Trigger::parse("Print") {
        for action in ShortcutAction::ALL {
            config.shortcuts.set(action, Slot::Key(trigger.clone()));
        }
    }
    Table::try_from(config).unwrap_or_default()
}

/// Takes the keys this build does not know out of a parsed config and returns them in place.
///
/// # Examples
///
/// ```ignore
/// let unknown = unknown::take(&mut table);
/// ```
pub fn take(table: &mut Table) -> Table {
    split(table, &KNOWN)
}

fn split(table: &mut Table, known: &Table) -> Table {
    let mut unknown = Table::new();
    for (key, value) in std::mem::take(table) {
        match (known.get(&key), value) {
            (None, value) => {
                unknown.insert(key, value);
            }
            (Some(Value::Table(inner)), Value::Table(mut section)) => {
                let rest = split(&mut section, inner);
                if !rest.is_empty() {
                    unknown.insert(key.clone(), Value::Table(rest));
                }
                table.insert(key, Value::Table(section));
            }
            (Some(_), value) => {
                table.insert(key, value);
            }
        }
    }
    unknown
}

/// Puts the keys from [`take`] back into an encoded config, never over a key it already has.
///
/// # Examples
///
/// ```ignore
/// unknown::restore(&mut table, &config.unknown);
/// ```
pub fn restore(table: &mut Table, unknown: &Table) {
    for (key, value) in unknown {
        match (table.get_mut(key), value) {
            (Some(Value::Table(section)), Value::Table(rest)) => restore(section, rest),
            (Some(_), _) => {}
            (None, value) => {
                table.insert(key.clone(), value.clone());
            }
        }
    }
}

/// Lists the unknown keys as dotted paths, naming an unknown section once.
///
/// # Examples
///
/// ```ignore
/// assert_eq!(unknown::names(&config.unknown), ["recording.someday"]);
/// ```
pub fn names(unknown: &Table) -> Vec<String> {
    paths(unknown, &KNOWN)
}

fn paths(unknown: &Table, known: &Table) -> Vec<String> {
    unknown
        .iter()
        .flat_map(|(key, value)| match (known.get(key), value) {
            (Some(Value::Table(inner)), Value::Table(rest)) => paths(rest, inner)
                .into_iter()
                .map(|path| format!("{}.{path}", key.escape_debug()))
                .collect(),
            _ => vec![key.escape_debug().to_string()],
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;

    fn expected_fields(table: Table) -> BTreeSet<String> {
        let error = table.try_into::<Config>().unwrap_err().to_string();
        let (_, fields) = error.split_once("expected").unwrap();
        fields
            .split('`')
            .skip(1)
            .step_by(2)
            .map(str::to_owned)
            .filter(|field| !field.contains('.') && !field.is_empty())
            .collect()
    }

    fn assert_complete(known: &Table, trail: &[String]) {
        let mut probe = Table::from_iter([("zz-probe".to_owned(), Value::Boolean(true))]);
        for section in trail.iter().rev() {
            probe = Table::from_iter([(section.clone(), Value::Table(probe))]);
        }
        probe.entry("version").or_insert(Value::Integer(1));
        let mut accepted = expected_fields(probe);
        if let Some(section) = trail.last()
            && !known.contains_key(section)
        {
            accepted.remove(section);
        }
        let listed: BTreeSet<String> = known.keys().cloned().collect();
        assert_eq!(listed, accepted, "{trail:?}");
        for (key, value) in known {
            if let Value::Table(inner) = value {
                let mut trail = trail.to_vec();
                trail.push(key.clone());
                assert_complete(inner, &trail);
            }
        }
    }

    #[test]
    fn knows_every_key_the_config_reads() {
        assert_complete(&KNOWN, &[]);
    }

    #[test]
    fn takes_and_names_unknown_keys_and_sections() {
        let mut table: Table = toml::from_str(
            "later = 1\n[recording]\nmicrophone = true\nsomeday = \"soon\"\n\
             [drawing.keys]\nlaser = \"k\"\n[cloud]\nhost = \"x\"\n[cloud.deep]\na = 1",
        )
        .unwrap();
        let unknown = take(&mut table);
        assert_eq!(
            names(&unknown),
            ["cloud", "drawing.keys.laser", "later", "recording.someday"]
        );
        let known: Vec<&String> = table["recording"].as_table().unwrap().keys().collect();
        assert_eq!(known, ["microphone"]);
        assert!(table["drawing"]["keys"].as_table().unwrap().is_empty());
        assert_eq!(table.len(), 2);
    }

    #[test]
    fn escapes_control_characters_in_the_names_it_shows() {
        let mut table: Table =
            toml::from_str("[recording]\n\"\\u001b[31mred\" = 1\n[\"a\\u0007b\"]\nc = 1").unwrap();
        let listed = names(&take(&mut table)).join(", ");
        assert!(!listed.chars().any(char::is_control), "{listed:?}");
        assert!(listed.contains("recording.\\u{1b}[31mred"));
    }

    #[test]
    fn restores_unknown_keys_without_replacing_known_ones() {
        let mut table: Table = toml::from_str("[dock]\nenabled = true").unwrap();
        let unknown: Table = toml::from_str("[dock]\nenabled = false\nwidth = 3").unwrap();
        restore(&mut table, &unknown);
        assert_eq!(table["dock"]["enabled"], Value::Boolean(true));
        assert_eq!(table["dock"]["width"], Value::Integer(3));
    }
}
