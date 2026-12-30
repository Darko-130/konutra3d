//! File format: versioned JSON.
//!
//! Every slider is stored under its fixed name (`Param::id`), paired sliders
//! with `left` and `right`. Numbers are written without loss, so a loaded
//! figure is exactly the saved one.

use crate::{
    Garment, Language, Slot,
    character::{Character, Param, Side},
    look::Eyes,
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
            },
            Language::German => match self {
                Self::NotJson(e) => format!("kein gültiges JSON ({e})"),
                Self::WrongFormat => "keine Datei von Konutra3D".into(),
                Self::UnsupportedVersion(v) => format!("Dateiversion {v} wird nicht unterstützt"),
                Self::UnknownParam(name) => format!("unbekannter Regler „{name}“"),
                Self::InvalidValue(name) => format!("ungültiger Wert bei „{name}“"),
                Self::UnknownGarment(name) => format!("unbekanntes Kleidungsstück „{name}“"),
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
    fn missing_sliders_keep_defaults() {
        let text = r#"{"format":"charakter-editor","version":1,"values":{"Weight":0.5}}"#;
        let c = from_json(text).unwrap();
        assert_eq!(c.get(Param::Weight, Side::Left), 0.5);
        assert_eq!(c.get(Param::Age, Side::Left), -1.0);
        assert_eq!((c.outfit, c.look), Default::default());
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
