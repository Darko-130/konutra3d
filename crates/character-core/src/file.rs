//! File format: versioned JSON.
//!
//! Every slider is stored under its fixed name (`Param::id`), paired sliders
//! with `left` and `right`. Numbers are written without loss, so a loaded
//! figure is exactly the saved one.

use crate::{
    Garment, Language, Slot,
    character::{Character, Param, Side},
    details::Detail,
    look::{Eyes, Look},
};
use serde_json::{Map, Value, json};
use std::fmt;

/// The program's former name; kept so that saved figures stay readable.
const FORMAT: &str = "charakter-editor";
const VERSION: u64 = 1;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FileError {
    NotJson(String),
    WrongFormat,
    UnsupportedVersion(u64),
    UnknownParam(String),
    InvalidValue(String),
    UnknownGarment(String),
    UnknownEntry(String),
}

impl FileError {
    pub fn text(&self, language: Language) -> String {
        match language {
            Language::English => match self {
                Self::NotJson(e) => format!("not valid JSON ({e})"),
                Self::WrongFormat => "not a Konutra3D file".into(),
                Self::UnsupportedVersion(v) => format!("file version {v} is not supported"),
                Self::UnknownParam(name) => format!("unknown slider “{name}”"),
                Self::InvalidValue(name) => format!("invalid value for “{name}”"),
                Self::UnknownGarment(name) => format!("unknown garment “{name}”"),
                Self::UnknownEntry(name) => format!("unknown entry “{name}”"),
            },
            Language::German => match self {
                Self::NotJson(e) => format!("kein gültiges JSON ({e})"),
                Self::WrongFormat => "keine Datei von Konutra3D".into(),
                Self::UnsupportedVersion(v) => format!("Dateiversion {v} wird nicht unterstützt"),
                Self::UnknownParam(name) => format!("unbekannter Regler „{name}“"),
                Self::InvalidValue(name) => format!("ungültiger Wert bei „{name}“"),
                Self::UnknownGarment(name) => format!("unbekanntes Kleidungsstück „{name}“"),
                Self::UnknownEntry(name) => format!("unbekannter Eintrag „{name}“"),
            },
        }
    }
}

impl fmt::Display for FileError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.text(Language::English))
    }
}

impl std::error::Error for FileError {}

pub fn to_json(character: &Character) -> String {
    let values: Map<String, Value> = Param::ALL
        .iter()
        .map(|&param| {
            // f64 represents every f32 value exactly.
            let [left, right] = Side::BOTH.map(|side| f64::from(character.get(param, side)));
            let value = if param.has_sides() {
                json!({ "left": left, "right": right })
            } else {
                json!(left)
            };
            (param.id().to_owned(), value)
        })
        .collect();
    let outfit: Map<String, Value> = Slot::ALL
        .into_iter()
        .map(|slot| {
            let garment = character.outfit.get(slot).map(Garment::id);
            let color = hex(character.outfit.color(slot));
            (
                slot.id().to_owned(),
                json!({ "garment": garment, "color": color }),
            )
        })
        .collect();
    let look = &character.look;
    let details: Map<String, Value> = Detail::ALL
        .iter()
        .map(|&detail| {
            let amount = look.details.get(detail);
            let mut entry = json!({ "strength": amount.strength });
            if detail.default_color().is_some() {
                entry["color"] = hex(amount.color).into();
            }
            (detail.id().to_owned(), entry)
        })
        .collect();
    let file = json!({
        "format": FORMAT,
        "version": VERSION,
        "values": values,
        "outfit": outfit,
        "look": {
            "skin": hex(look.skin),
            "lips": hex(look.lips),
            "eyes": look.eyes.id(),
            "iris": hex(look.iris),
        },
        "details": details,
    });
    format!("{file:#}\n")
}

/// Missing sliders keep their default value. Files from before there were clothes
/// or colours give a figure without clothes and in the usual colours.
pub fn from_json(text: &str) -> Result<Character, FileError> {
    let file: Value = serde_json::from_str(text).map_err(|e| FileError::NotJson(e.to_string()))?;
    if file["format"] != FORMAT {
        return Err(FileError::WrongFormat);
    }
    match file["version"].as_u64() {
        Some(VERSION) => {}
        Some(other) => return Err(FileError::UnsupportedVersion(other)),
        None => return Err(FileError::WrongFormat),
    }
    let values = file["values"].as_object().ok_or(FileError::WrongFormat)?;

    let mut character = Character::default();
    for (name, value) in values {
        let param = *Param::ALL
            .iter()
            .find(|p| p.id() == name)
            .ok_or_else(|| FileError::UnknownParam(name.clone()))?;
        let number = |value: &Value| {
            value
                .as_f64()
                .filter(|x| (-1.0..=1.0).contains(x))
                .map(|x| x as f32)
                .ok_or_else(|| FileError::InvalidValue(name.clone()))
        };
        if param.has_sides() {
            character.set_side(param, Side::Left, number(&value["left"])?);
            character.set_side(param, Side::Right, number(&value["right"])?);
        } else {
            character.set(param, number(value)?);
        }
    }
    let color = |value: &Value, name: &str| match value.as_str() {
        Some(text) => parse_color(text)
            .map(Some)
            .ok_or_else(|| FileError::InvalidValue(name.to_owned())),
        None => Ok(None),
    };
    for slot in Slot::ALL {
        let entry = &file["outfit"][slot.id()];
        if entry.get("garment").is_some_and(Value::is_null) {
            character.outfit.take_off(slot);
        }
        if let Some(id) = entry["garment"].as_str() {
            let garment = Garment::ALL
                .iter()
                .find(|g| g.id() == id && g.slot() == slot)
                .ok_or_else(|| FileError::UnknownGarment(id.to_owned()))?;
            character.outfit.wear(*garment);
        }
        if let Some(color) = color(&entry["color"], slot.id())? {
            character.outfit.set_color(slot, color);
        }
    }
    for &detail in Detail::ALL {
        let entry = &file["details"][detail.id()];
        let invalid = || FileError::InvalidValue(detail.id().into());
        let amount = character.look.details.get_mut(detail);
        if let Some(strength) = entry.get("strength") {
            let strength = strength.as_u64().filter(|&s| s <= 100);
            amount.strength = strength.ok_or_else(invalid)? as u8;
        }
        if detail.default_color().is_some()
            && let Some(color) = color(&entry["color"], detail.id())?
        {
            amount.color = color;
        }
    }
    let look = &file["look"];
    for (name, target) in [
        ("skin", &mut character.look.skin),
        ("lips", &mut character.look.lips),
        ("iris", &mut character.look.iris),
    ] {
        if let Some(color) = color(&look[name], name)? {
            *target = color;
        }
    }
    if let Some(id) = look["eyes"].as_str() {
        let eyes = Eyes::ALL.iter().find(|eyes| eyes.id() == id);
        character.look.eyes = *eyes.ok_or_else(|| FileError::InvalidValue("eyes".into()))?;
    }
    Ok(character)
}

/// Applies changes in the shape of a file with `values`, `outfit`, `look` and
/// `details`.
///
/// Everything that is not mentioned stays. Short forms are fine: one number for
/// both sides, just the name of a garment, or just the strength of a detail. A new skin colour brings matching
/// lips unless they are given as well.
pub fn update(character: &Character, changes: &Map<String, Value>) -> Result<Character, FileError> {
    let unknown = |name: &str| FileError::UnknownEntry(name.to_owned());
    let invalid = |name: &str| FileError::InvalidValue(name.to_owned());
    let mut file: Value =
        serde_json::from_str(&to_json(character)).expect("own files are valid JSON");
    for (section, changes) in changes {
        if !["values", "outfit", "look", "details"].contains(&section.as_str()) {
            return Err(unknown(section));
        }
        let entries = file[section].as_object_mut().expect("part of every file");
        for (name, change) in changes.as_object().ok_or_else(|| invalid(section))? {
            let entry = entries
                .get_mut(name)
                .ok_or_else(|| match section.as_str() {
                    "values" => FileError::UnknownParam(name.clone()),
                    _ => unknown(name),
                })?;
            match (entry.as_object_mut(), change) {
                (None, _) => *entry = change.clone(),
                (Some(parts), Value::Object(changes)) => {
                    for (part, change) in changes {
                        *parts.get_mut(part).ok_or_else(|| unknown(part))? = change.clone();
                    }
                }
                (Some(parts), _) if section == "outfit" => {
                    parts.insert("garment".into(), change.clone());
                }
                (Some(parts), _) if section == "details" => {
                    parts.insert("strength".into(), change.clone());
                }
                (Some(parts), _) => parts.values_mut().for_each(|part| *part = change.clone()),
            }
        }
    }
    // The reader of files skips anything that is not text.
    let texts = |entry: &Value| entry.is_string();
    for (name, entry) in file["look"].as_object().expect("part of every file") {
        if !texts(entry) {
            return Err(invalid(name));
        }
    }
    for (name, entry) in file["outfit"].as_object().expect("part of every file") {
        let garment = &entry["garment"];
        if !(garment.is_null() || texts(garment)) || !texts(&entry["color"]) {
            return Err(invalid(name));
        }
    }
    for (name, entry) in file["details"].as_object().expect("part of every file") {
        if entry.get("color").is_some_and(|color| !texts(color)) {
            return Err(invalid(name));
        }
    }
    // What is put on decides whether it is a dress or top and bottom.
    let puts_on = |slot: Slot| {
        let entry = changes
            .get("outfit")
            .and_then(|outfit| outfit.get(slot.id()));
        entry.is_some_and(|entry| {
            let garment = entry.as_object().map_or(Some(entry), |e| e.get("garment"));
            garment.is_some_and(Value::is_string)
        })
    };
    if !puts_on(Slot::Dress) && [Slot::Top, Slot::Bottom].into_iter().any(puts_on) {
        file["outfit"][Slot::Dress.id()]["garment"] = Value::Null;
    } else if puts_on(Slot::Dress) {
        for slot in [Slot::Top, Slot::Bottom] {
            file["outfit"][slot.id()]["garment"] = Value::Null;
        }
    }
    let mut changed = from_json(&file.to_string())?;
    let look = changes.get("look");
    let mentioned = |name| look.is_some_and(|look| look.get(name).is_some());
    if mentioned("skin") && !mentioned("lips") {
        changed.look.lips = Look::with_skin(changed.look.skin).lips;
    }
    Ok(changed)
}

fn hex([r, g, b]: [u8; 3]) -> String {
    format!("#{r:02x}{g:02x}{b:02x}")
}

/// Reads `#rrggbb`.
fn parse_color(text: &str) -> Option<[u8; 3]> {
    let digits = text.strip_prefix('#')?;
    if digits.len() != 6 || !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let number = u32::from_str_radix(digits, 16).ok()?;
    let [_, r, g, b] = number.to_be_bytes();
    Some([r, g, b])
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Figure with odd values that differ for every slider and side.
    fn odd_character() -> Character {
        let mut c = Character::default();
        for (i, &param) in Param::ALL.iter().enumerate() {
            c.set_side(param, Side::Left, (i as f32 * 0.731).sin());
            c.set_side(param, Side::Right, (i as f32 * 1.317).cos() / 3.0);
        }
        c.outfit.wear(Garment::Braid);
        c.outfit.wear(Garment::CasualShoes);
        c.outfit.set_color(Slot::Shoes, [1, 2, 254]);
        c.outfit.wear(Garment::BushyBrows);
        c.outfit.take_off(Slot::Lashes);
        c.look.skin = [3, 200, 77];
        c.look.eyes = Eyes::Dragon;
        c.look.details.get_mut(Detail::Freckles).strength = 37;
        *c.look.details.get_mut(Detail::Rouge) = crate::details::Amount {
            strength: 100,
            color: [9, 8, 7],
        };
        c
    }

    #[test]
    fn round_trip_is_exact() {
        let saved = odd_character();
        let loaded = from_json(&to_json(&saved)).unwrap();
        assert_eq!(saved, loaded);
        let m = crate::Morpher::embedded().unwrap();
        assert_eq!(m.positions(&saved), m.positions(&loaded));
    }

    #[test]
    fn details_can_be_changed_and_are_checked() {
        let change = |details: Value| {
            let changes = json!({ "details": details });
            update(&odd_character(), changes.as_object().unwrap())
        };
        let changed = change(json!({ "Moles": 20, "Rouge": { "color": "#010203" } })).unwrap();
        let details = changed.look.details;
        assert_eq!(details.get(Detail::Moles).strength, 20);
        assert_eq!(details.get(Detail::Freckles).strength, 37);
        let rouge = details.get(Detail::Rouge);
        assert_eq!((rouge.strength, rouge.color), (100, [1, 2, 3]));
        for wrong in [
            json!({ "Moles": 101 }),
            json!({ "Moles": 0.5 }),
            json!({ "Moles": null }),
            json!({ "Moles": { "color": "#010203" } }),
            json!({ "Rouge": { "color": 3 } }),
            json!({ "Rouge": { "color": "red" } }),
            json!({ "Scales": 10 }),
        ] {
            assert!(change(wrong.clone()).is_err(), "{wrong}");
        }
    }

    #[test]
    fn missing_sliders_keep_defaults() {
        let text = r#"{"format":"charakter-editor","version":1,"values":{"Weight":0.5}}"#;
        let c = from_json(text).unwrap();
        assert_eq!(c.get(Param::Weight, Side::Left), 0.5);
        assert_eq!(c.get(Param::Age, Side::Left), -1.0);
        assert_eq!((c.outfit, c.look), Default::default());
    }

    #[test]
    fn updates_change_only_what_they_mention() {
        let before = odd_character();
        let apply = |text: &str| {
            let changes: Value = serde_json::from_str(text).unwrap();
            update(&before, changes.as_object().unwrap())
        };
        assert_eq!(apply("{}").unwrap(), before);
        let after = apply(
            r##"{"values":{"Weight":0.5,"EarSize":0.25,"EyeSize":{"left":1}},
                "outfit":{"Hair":"Bob","Top":{"color":"#010203"},"Shoes":null},
                "look":{"skin":"#806040"}}"##,
        )
        .unwrap();
        let dressed = |text: &str| apply(text).unwrap().outfit.worn().collect::<Vec<_>>();
        let gown = dressed(r#"{"outfit":{"Dress":"EveningGown"}}"#);
        assert!(gown.contains(&Garment::EveningGown));
        let changes = json!({ "outfit": { "Top": { "garment": "Shirt" } } });
        let mut in_dress = before.clone();
        in_dress.outfit.wear(Garment::EveningGown);
        let changed = update(&in_dress, changes.as_object().unwrap()).unwrap();
        assert_eq!(changed.outfit.get(Slot::Dress), None);
        assert_eq!(changed.outfit.get(Slot::Top), Some(Garment::Shirt));

        let mut expected = before.clone();
        expected.set(Param::Weight, 0.5);
        expected.set(Param::EarSize, 0.25);
        expected.set_side(Param::EyeSize, Side::Left, 1.0);
        expected.outfit.wear(Garment::Bob);
        expected.outfit.set_color(Slot::Top, [1, 2, 3]);
        expected.outfit.take_off(Slot::Shoes);
        let Look { skin, lips, .. } = Look::with_skin([128, 96, 64]);
        (expected.look.skin, expected.look.lips) = (skin, lips);
        assert_eq!(after, expected);

        for (bad, name) in [
            (r#"{"value":{}}"#, "value"),
            (r#"{"outfit":{"Cap":"Hat"}}"#, "Cap"),
            (r#"{"outfit":{"Hair":{"colour":"x"}}}"#, "colour"),
            (r#"{"values":{"EarSize":{"up":1}}}"#, "up"),
        ] {
            assert_eq!(apply(bad), Err(FileError::UnknownEntry(name.into())));
        }
        for (bad, name) in [
            (r#"{"values":3}"#, "values"),
            (r#"{"values":{"Age":-2}}"#, "Age"),
            (r#"{"look":{"skin":7}}"#, "skin"),
            (r#"{"outfit":{"Hair":7}}"#, "Hair"),
        ] {
            assert_eq!(apply(bad), Err(FileError::InvalidValue(name.into())));
        }
    }

    #[test]
    fn bad_files_are_explained() {
        let file = |version: &str, values: &str| {
            from_json(&format!(
                r#"{{"format":"charakter-editor","version":{version},"values":{{{values}}}}}"#
            ))
        };
        assert!(matches!(from_json("{"), Err(FileError::NotJson(_))));
        assert_eq!(from_json("[]"), Err(FileError::WrongFormat));
        assert_eq!(file("2", ""), Err(FileError::UnsupportedVersion(2)));
        assert_eq!(
            file("1", r#""Tail":1"#),
            Err(FileError::UnknownParam("Tail".into()))
        );
        let outfit = |text: &str| {
            from_json(&format!(
                r#"{{"format":"charakter-editor","version":1,"values":{{}},"outfit":{{{text}}}}}"#
            ))
        };
        for wrong in ["Cape", "Jeans"] {
            assert_eq!(
                outfit(&format!(r#""Hair":{{"garment":"{wrong}"}}"#)),
                Err(FileError::UnknownGarment(wrong.into()))
            );
        }
        for bad in ["red", "#12345", "#+12345", "#ääa"] {
            let result = outfit(&format!(r#""Top":{{"color":"{bad}"}}"#));
            assert_eq!(result, Err(FileError::InvalidValue("Top".into())));
        }
        let look = |text: &str| {
            from_json(&format!(
                r#"{{"format":"charakter-editor","version":1,"values":{{}},"look":{{{text}}}}}"#
            ))
        };
        for (name, bad) in [("skin", r#""skin":"pink""#), ("eyes", r#""eyes":"Laser""#)] {
            assert_eq!(look(bad), Err(FileError::InvalidValue(name.into())));
        }
        for bad in [r#""Weight":3"#, r#""Weight":"x""#, r#""EarSize":0.5"#] {
            assert!(matches!(file("1", bad), Err(FileError::InvalidValue(_))));
        }
    }
}
