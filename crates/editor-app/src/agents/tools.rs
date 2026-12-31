//! The tools themselves: what agents see and what happens.

use super::{Editor, Outcome};
use crate::{camera::ViewPreset, document::Message, library::stem, ui::Tab};
use character_core::{
    Character, Detail, Eyes, Garment, Language, Param, Region, Slot, Style, animation::Motion,
    expression::EXPRESSIONS, features::Feature, file, look::EyeKind, presets::PRESETS,
};
use serde_json::{Map, Value, json};
use std::{
    path::PathBuf,
    time::{SystemTime, UNIX_EPOCH},
};

pub const INSTRUCTIONS: &str = "\
Konutra3D is a desktop editor for realistic 3D human characters. All figures are adults \
(25 to 90 years). The tools control the editor window that is open on the user's screen, \
so the user sees every change and can undo it.

Start with get_figure and list_options. Change the figure with change_figure, and check \
the result with take_picture from several views. Sliders go from -1 to 1; values between \
-0.5 and 0.5 look natural, larger ones are for striking figures. Save or export only when \
the user asks for it, and to a path they agree with.

Some eyes and garments need credit to their author; the tools report it in `credits`. Pass \
this on to the user, and also that published figures must credit Konutra3D.";

const EN: Language = Language::English;

/// Parts of the figure that can be rerolled.
const PARTS: [&str; 6] = ["Whole", "Body", "Face", "Expression", "Look", "Clothes"];
const NEUTRAL: &str = "Neutral";
const REST: &str = "None";

fn definition(name: &str, title: &str, description: &str, properties: Value) -> Value {
    definition_with(name, title, description, properties, &[])
}

fn definition_with(
    name: &str,
    title: &str,
    description: &str,
    properties: Value,
    required: &[&str],
) -> Value {
    let read_only = ["get_figure", "list_options"].contains(&name);
    // Undo brings figures back, but not files and unsaved work.
    let destructive = ["open_figure", "save_figure", "export_glb"].contains(&name);
    json!({
        "name": name,
        "title": title,
        "description": description,
        "inputSchema": {
            "type": "object",
            "properties": properties,
            "required": required,
            "additionalProperties": false,
        },
        "annotations": {
            "readOnlyHint": read_only,
            "destructiveHint": destructive,
            "openWorldHint": false,
        },
    })
}

pub fn definitions() -> Vec<Value> {
    let color = |what: &str| json!({ "type": "string", "pattern": "^#[0-9a-fA-F]{6}$", "description": what });
    let views = ViewPreset::ALL.map(|(view, _)| view.id());
    let strength = json!({ "type": "integer", "minimum": 0, "maximum": 100 });
    let view = json!({ "type": "string", "enum": views, "description": "Where the camera looks" });
    let file = |extension: &str| {
        let text = format!("Absolute path, ending in {extension}. The folder has to exist.");
        json!({ "type": "string", "description": text })
    };
    let overwrite = json!({
        "type": "boolean",
        "description": "Replace an existing file. Only if the user agreed.",
    });
    let side = json!({ "type": "number", "minimum": -1, "maximum": 1 });
    let presets: Vec<_> = PRESETS.iter().map(|preset| preset.name(EN)).collect();
    let expressions = EXPRESSIONS.iter().map(|expression| expression.id);
    let expressions: Vec<_> = [NEUTRAL].into_iter().chain(expressions).collect();
    let features: Map<_, _> = Feature::ALL
        .into_iter()
        .map(|feature| {
            let shapes: Vec<_> = feature.shapes().map(|shape| shape.id).collect();
            let choice = json!({ "type": "string", "enum": shapes });
            (feature.id().to_lowercase(), choice)
        })
        .collect();
    let motions = Motion::ALL.map(Motion::id);
    let motions: Vec<_> = [REST].into_iter().chain(motions).collect();
    vec![
        definition(
            "get_figure",
            "Read the figure",
            "Current figure: height, every slider that is not at its default, look, clothes, \
             file and required credits.",
            json!({}),
        ),
        definition(
            "list_options",
            "List all options",
            "All sliders by body region, and the names of garments, eyes, presets, motions \
             and views.",
            json!({}),
        ),
        definition(
            "change_figure",
            "Change the figure",
            "Changes shape, look, skin details, make-up and clothes in one step. Everything that is not mentioned \
             stays as it is. Names come from list_options.",
            json!({
                "values": {
                    "type": "object",
                    "description": "Sliders from -1 to 1, such as {\"Weight\": 0.3}; some \
                        expressions start at 0. Sliders \
                        with sides take one number for both, or {\"left\": …, \"right\": …}. \
                        Gender: -1 female to 1 male. Age: -1 is 25 years, 1 is 90 years.",
                    "additionalProperties": {
                        "anyOf": [side, {
                            "type": "object",
                            "properties": { "left": side, "right": side },
                            "additionalProperties": false,
                        }],
                    },
                },
                "look": {
                    "type": "object",
                    "properties": {
                        "skin": color("Skin colour as #rrggbb. Brings matching lips along."),
                        "lips": color("Lip colour as #rrggbb"),
                        "eyes": { "type": "string", "description": "Name of the eyes" },
                        "iris": color("Colour of the eyes “Custom” as #rrggbb"),
                    },
                    "additionalProperties": false,
                },
                "details": {
                    "type": "object",
                    "description": "Skin details and make-up by name, such as \
                        {\"Freckles\": 40, \"Lipstick\": {\"strength\": 80, \"color\": \
                        \"#a02030\"}}. Strength goes from 0 to 100.",
                    "additionalProperties": {
                        "anyOf": [strength, {
                            "type": "object",
                            "properties": {
                                "strength": strength,
                                "color": color("Colour as #rrggbb, only for some"),
                            },
                            "additionalProperties": false,
                        }],
                    },
                },
                "outfit": {
                    "type": "object",
                    "description": "By slot, such as {\"Hair\": {\"garment\": \"Bob\", \
                        \"color\": \"#5c3e2a\"}, \"Shoes\": {\"garment\": null}}. null takes \
                        off; a slot without color keeps its colour. A dress replaces top \
                        and bottom.",
                    "additionalProperties": {
                        "type": "object",
                        "properties": {
                            "garment": { "type": ["string", "null"] },
                            "color": color("Colour as #rrggbb"),
                        },
                        "additionalProperties": false,
                    },
                },
            }),
        ),
        definition_with(
            "apply_preset",
            "Apply a preset",
            "Starts from a ready-made body and face with a neutral expression. Look and \
             clothes stay, but wrinkles follow the age.",
            json!({ "preset": { "type": "string", "enum": presets } }),
            &["preset"],
        ),
        definition(
            "set_face_shape",
            "Choose shapes for the face",
            "Gives single features of the face a ready-made shape. The rest of the figure \
             stays; refine the result with the sliders of change_figure.",
            features.into(),
        ),
        definition_with(
            "set_expression",
            "Set the expression",
            "Gives the face a ready-made expression in place of the current one. Mix your own \
             with the sliders in the groups “Expression” of change_figure.",
            json!({
                "expression": { "type": "string", "enum": expressions },
                "strength": {
                    "type": "number",
                    "minimum": 0,
                    "maximum": 1,
                    "description": "1 if not given",
                },
            }),
            &["expression"],
        ),
        definition(
            "randomize",
            "Randomise",
            "Rerolls the figure or a part of it. “Whole” keeps clothes and expression.",
            json!({
                "part": { "type": "string", "enum": PARTS, "default": PARTS[0] },
                "seed": {
                    "type": "integer",
                    "minimum": 0,
                    "description": "The same seed gives the same result",
                },
            }),
        ),
        definition(
            "reset_figure",
            "Start over",
            "Neutral figure without clothes, like “New”. Can be undone.",
            json!({}),
        ),
        definition("undo", "Undo", "Takes back the last step.", json!({})),
        definition(
            "redo",
            "Redo",
            "Repeats the step taken back last.",
            json!({}),
        ),
        definition(
            "set_view",
            "Set the view",
            "Changes only what the window shows, not the figure: camera, motion, clothes \
             and colours.",
            json!({
                "view": view,
                "motion": {
                    "type": "string",
                    "enum": motions,
                    "description": "Plays a motion; “None” returns to the rest pose",
                },
                "phase": {
                    "type": "number",
                    "minimum": 0,
                    "maximum": 1,
                    "description": "Freezes the motion at this point, for a picture for example",
                },
                "clothes": { "type": "boolean", "description": "Show hair and clothes" },
                "colors": { "type": "boolean", "description": "Off: grey clay look" },
            }),
        ),
        definition(
            "take_picture",
            "Take a picture",
            "Picture of the figure as the window shows it.",
            json!({ "view": view }),
        ),
        definition(
            "list_figures",
            "List saved figures",
            "Names and files of all figures in the user's library, and the folder for new ones.",
            json!({}),
        ),
        definition_with(
            "open_figure",
            "Open a figure",
            "Opens a saved figure.",
            json!({
                "path": file(".json"),
                "discard_unsaved": {
                    "type": "boolean",
                    "description": "Give up unsaved changes. Only if the user agreed.",
                },
            }),
            &["path"],
        ),
        definition_with(
            "save_figure",
            "Save the figure",
            "Saves the figure so that Konutra3D can open it again, and lists it in the \
             library. The folder of the library itself is created if necessary.",
            json!({ "path": file(".json"), "overwrite": overwrite }),
            &["path"],
        ),
        definition_with(
            "export_glb",
            "Export as GLB",
            "Exports the figure with clothes, textures, skeleton and all motions, for \
             Blender, Godot and others.",
            json!({
                "path": file(".glb"),
                "for_godot": {
                    "type": "boolean",
                    "description": "56 bones that match Godot's humanoid profile, with import \
                        settings, instead of all 163",
                },
                "overwrite": overwrite,
            }),
            &["path"],
        ),
    ]
}

fn options() -> Value {
    let mut sliders = Map::new();
    for (group, regions) in [
        ("Body", Region::BODY),
        ("Face", Region::FACE),
        ("Expression", Region::EXPRESSION),
        ("Motion", Region::MOTION),
    ] {
        for &region in regions {
            let params = Param::ALL.iter().filter(|p| p.region() == region);
            let names: Map<_, _> = params
                .map(|p| {
                    let sides = if p.has_sides() { " (has sides)" } else { "" };
                    (p.id().to_owned(), format!("{}{sides}", p.label(EN)).into())
                })
                .collect();
            sliders.insert(format!("{group}: {}", region.label(EN)), names.into());
        }
    }
    let garments: Map<_, _> = Slot::ALL
        .into_iter()
        .map(|slot| {
            let names: Map<_, _> = Garment::of(slot)
                .map(|g| (g.id().to_owned(), g.label(EN).into()))
                .collect();
            (slot.id().to_owned(), names.into())
        })
        .collect();
    let eyes: Map<_, _> = EyeKind::ALL
        .into_iter()
        .map(|kind| {
            let names = Eyes::ALL.iter().filter(|eyes| eyes.kind() == kind);
            let names: Vec<_> = names.map(|eyes| eyes.id()).collect();
            (kind.label(EN).to_owned(), names.into())
        })
        .collect();
    let names_of = |makeup: bool| -> Vec<_> {
        let details = Detail::ALL.iter().filter(|d| d.is_makeup() == makeup);
        details.map(|detail| detail.id()).collect()
    };
    let usual_for = |style: Style| -> Vec<_> {
        let garments = Garment::ALL.iter().filter(|g| g.style() == style);
        garments.map(|garment| garment.id()).collect()
    };
    let credited: Vec<_> = Eyes::ALL.iter().filter(|e| e.credit().is_some()).collect();
    json!({
        "sliders": sliders,
        "garments": garments,
        "garments_usual_for": {
            "women": usual_for(Style::Women),
            "men": usual_for(Style::Men),
            "note": "Everybody can wear everything.",
        },
        "eyes": eyes,
        "garments_that_need_credit": Garment::ALL
            .iter()
            .filter(|garment| garment.credit().is_some())
            .map(|garment| garment.id())
            .collect::<Vec<_>>(),
        "skin_details": names_of(false),
        "make_up": names_of(true),
        "details_with_colour": Detail::ALL
            .iter()
            .filter(|detail| detail.default_color().is_some())
            .map(|detail| detail.id())
            .collect::<Vec<_>>(),
        "eyes_that_need_credit": credited.iter().map(|e| e.id()).collect::<Vec<_>>(),
        "presets": PRESETS.iter().map(|p| p.name(EN)).collect::<Vec<_>>(),
        "expressions": EXPRESSIONS.iter().map(|e| e.id).collect::<Vec<_>>(),
        "motions": Motion::ALL.map(Motion::id),
        "views": ViewPreset::ALL.map(|(view, _)| view.id()),
    })
}

/// The figure as in a file, but without sliders in their default position.
fn describe(character: &Character) -> Value {
    let parse = |character: &Character| -> Value {
        serde_json::from_str(&file::to_json(character)).expect("own files are valid JSON")
    };
    let [mut figure, default] = [parse(character), parse(&Character::default())];
    if let Some(values) = figure["values"].as_object_mut() {
        values.retain(|name, value| *value != default["values"][name]);
    }
    if let Some(details) = figure["details"].as_object_mut() {
        details.retain(|name, value| *value != default["details"][name]);
    }
    json!({
        "values": figure["values"],
        "details": figure["details"],
        "look": figure["look"],
        "outfit": figure["outfit"],
    })
}

/// Arguments of a call. Wrong kinds are reported, not ignored.
struct Arguments<'a>(&'a Map<String, Value>);

impl<'a> Arguments<'a> {
    fn get<T>(
        &self,
        name: &str,
        kind: &str,
        read: impl Fn(&'a Value) -> Option<T>,
    ) -> Result<Option<T>, String> {
        match self.0.get(name) {
            None | Some(Value::Null) => Ok(None),
            Some(value) => read(value)
                .map(Some)
                .ok_or_else(|| format!("“{name}” has to be {kind}")),
        }
    }

    fn text(&self, name: &str) -> Result<Option<&'a str>, String> {
        self.get(name, "text", Value::as_str)
    }

    fn flag(&self, name: &str) -> Result<Option<bool>, String> {
        self.get(name, "true or false", Value::as_bool)
    }

    /// One of the given names.
    fn choice<T: Clone>(
        &self,
        name: &str,
        choices: &[(&'static str, T)],
    ) -> Result<Option<T>, String> {
        let Some(wanted) = self.text(name)? else {
            return Ok(None);
        };
        let found = choices.iter().find(|(id, _)| *id == wanted);
        let names = || choices.iter().map(|(id, _)| *id).collect::<Vec<_>>();
        found
            .map(|(_, choice)| Some(choice.clone()))
            .ok_or_else(|| format!("“{name}” has to be one of: {}", names().join(", ")))
    }

    fn path(&self, extension: &str) -> Result<PathBuf, String> {
        let path = PathBuf::from(self.text("path")?.ok_or("“path” is missing")?);
        if !path.is_absolute() {
            return Err("“path” has to be absolute, starting with /".into());
        }
        if path.extension().is_none_or(|e| e != extension) {
            return Err(format!("“path” has to end in .{extension}"));
        }
        Ok(path)
    }

    /// Path to write to. Existing files need permission.
    fn target(&self, extension: &str) -> Result<PathBuf, String> {
        let path = self.path(extension)?;
        if path.exists() && !self.flag("overwrite")?.unwrap_or(false) {
            return Err("This file exists already. Ask the user before replacing it.".into());
        }
        Ok(path)
    }
}

fn views() -> [(&'static str, ViewPreset); 7] {
    ViewPreset::ALL.map(|(view, _)| (view.id(), view))
}

impl Editor<'_, '_> {
    pub(super) fn run(&mut self, tool: &str, arguments: &Value) -> Result<Outcome, String> {
        let none = Map::new();
        let map = arguments.as_object().unwrap_or(&none);
        let arguments = Arguments(map);
        let mut character = self.figure.0.clone();
        Ok(match tool {
            "get_figure" => {
                let mut figure = describe(&character);
                figure["status"] = self.status();
                Outcome::Text(figure.to_string())
            }
            "list_options" => Outcome::Text(options().to_string()),
            "change_figure" => {
                let changed = file::update(&character, map).map_err(|e| {
                    format!("Nothing was changed: {e}. See list_options for names and ranges.")
                })?;
                self.change(tool, changed)
            }
            "apply_preset" => {
                let presets: Vec<_> = PRESETS.iter().map(|p| (p.name(EN), p)).collect();
                let preset = arguments.choice("preset", &presets)?;
                let mut figure = preset.ok_or("“preset” is missing")?.character();
                figure.outfit = character.outfit;
                figure.look = character.look;
                figure.age_skin();
                self.change(tool, figure)
            }
            "set_face_shape" => {
                let mut chosen = false;
                for feature in Feature::ALL {
                    let shapes: Vec<_> = feature.shapes().map(|s| (s.id, s)).collect();
                    let name = feature.id().to_lowercase();
                    if let Some(shape) = arguments.choice(&name, &shapes)? {
                        shape.apply(&mut character);
                        chosen = true;
                    }
                }
                if !chosen {
                    return Err("Name at least one feature, such as “nose”.".into());
                }
                self.change(tool, character)
            }
            "set_expression" => {
                let choices = EXPRESSIONS.iter().map(|e| (e.id, Some(e)));
                let choices: Vec<_> = [(NEUTRAL, None)].into_iter().chain(choices).collect();
                let expression = arguments.choice("expression", &choices)?;
                let strength = arguments.get("strength", "a number from 0 to 1", |value| {
                    value.as_f64().filter(|x| (0.0..=1.0).contains(x))
                })?;
                match expression.ok_or("“expression” is missing")? {
                    Some(expression) => {
                        character.express(expression, strength.unwrap_or(1.0) as f32);
                    }
                    None => character.relax(),
                }
                self.change(tool, character)
            }
            "randomize" => {
                let part = arguments.choice("part", &PARTS.map(|part| (part, part)))?;
                let seed = arguments.get("seed", "a whole number from 0", Value::as_u64)?;
                let seed = seed.unwrap_or_else(|| {
                    let now = SystemTime::now().duration_since(UNIX_EPOCH);
                    now.map_or(0, |time| time.as_nanos() as u64)
                });
                match part.unwrap_or(PARTS[0]) {
                    "Body" => character.randomize(Region::BODY, seed),
                    "Face" => character.randomize(Region::FACE, seed),
                    "Expression" => character.randomize_expression(seed),
                    "Look" => character.randomize_look(seed),
                    "Clothes" => character.randomize_outfit(seed),
                    _ => {
                        character.randomize(&[Region::BODY, Region::FACE].concat(), seed);
                        character.randomize_look(seed);
                    }
                }
                self.change(tool, character)
            }
            "reset_figure" => self.change(tool, Character::default()),
            "undo" | "redo" => {
                let history = &mut self.document.history;
                history.commit(&character);
                let step = if tool == "undo" {
                    history.undo()
                } else {
                    history.redo()
                };
                self.figure.0 = step
                    .cloned()
                    .ok_or(format!("There is nothing to {tool}."))?;
                self.document.message = Some(Message::Agent(tool.to_owned()));
                Outcome::Changed
            }
            "set_view" => {
                self.set_view(&arguments)?;
                Outcome::Text("Done".into())
            }
            "take_picture" => {
                if let Some(view) = arguments.choice("view", &views())? {
                    self.camera.1.show(view);
                }
                self.sculpt.hidden = true;
                Outcome::Picture
            }
            "list_figures" => {
                let files = self.library.files().into_iter();
                let figures = files.map(|path| json!({ "name": stem(&path), "path": path }));
                let list = json!({
                    "folder": self.library.folder(),
                    "figures": figures.collect::<Vec<_>>(),
                });
                Outcome::Text(list.to_string())
            }
            "open_figure" => {
                let path = arguments.path("json")?;
                let discard = arguments.flag("discard_unsaved")?.unwrap_or(false);
                if self.document.is_unsaved(&character) && !discard {
                    return Err("The current figure has unsaved changes. Ask the user \
                                whether to save or discard them."
                        .into());
                }
                let Some(opened) = self.document.open(path) else {
                    return Err(self.document.outcome().unwrap_or_else(|reason| reason));
                };
                self.change(tool, opened)
            }
            "save_figure" => {
                let path = arguments.target("json")?;
                if path.parent() == self.library.folder() {
                    self.library.prepare().map_err(|e| e.to_string())?;
                }
                self.document.save(&path, &character);
                Outcome::Text(self.document.outcome()?)
            }
            "export_glb" => {
                let path = arguments.target("glb")?;
                if arguments.flag("for_godot")?.unwrap_or(false) {
                    self.document
                        .export_godot(&path, &character, &self.shaper.0);
                } else {
                    self.document.export(&path, &character, &self.shaper.0);
                }
                let text = self.document.outcome()?;
                let credits = character.credits();
                Outcome::Text(credits.into_iter().fold(text, |text, credit| {
                    format!("{text}\nAlso credit: {credit}")
                }))
            }
            _ => return Err(format!("Unknown tool: {tool}")),
        })
    }

    fn set_view(&mut self, arguments: &Arguments) -> Result<(), String> {
        let motions = Motion::ALL.map(|motion| (motion.id(), Some(motion)));
        let motions: Vec<_> = [(REST, None)].into_iter().chain(motions).collect();
        // Check everything first, so that mistakes change nothing.
        let view = arguments.choice("view", &views())?;
        let motion = arguments.choice("motion", &motions)?;
        let phase = arguments.get("phase", "a number from 0 to 1", |value| {
            value.as_f64().filter(|x| (0.0..=1.0).contains(x))
        })?;
        let clothes = arguments.flag("clothes")?;
        let colors = arguments.flag("colors")?;

        if let Some(motion) = motion {
            // The tab decides whether the figure moves.
            *self.tab = match motion {
                Some(_) => Tab::Motion,
                None if *self.tab == Tab::Motion => Tab::Body,
                None => *self.tab,
            };
            self.playback.active = motion.is_some();
            self.playback.phase = 0.0;
            self.playback.playing = true;
            if let Some(motion) = motion {
                self.playback.motion = motion;
            }
        }
        if let Some(phase) = phase {
            self.playback.phase = phase as f32;
            self.playback.playing = false;
        }
        if let Some(clothes) = clothes {
            self.visible.clothes = clothes;
        }
        if let Some(colors) = colors {
            self.visible.colors = colors;
        }
        if let Some(view) = view {
            self.camera.1.show(view);
        }
        Ok(())
    }

    /// Short answer after a change.
    pub(super) fn report(&self) -> String {
        self.status().to_string()
    }

    fn status(&self) -> Value {
        let character = &self.figure.0;
        json!({
            "height_cm": (self.height.0 * 100.0).round(),
            "file": self.document.path(),
            "unsaved_changes": self.document.is_unsaved(character),
            "credits": character.credits(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn definitions_are_complete_and_unique() {
        let tools = definitions();
        let mut names: Vec<_> = tools.iter().map(|t| t["name"].as_str().unwrap()).collect();
        assert_eq!(names.len(), 16);
        for tool in &tools {
            assert_eq!(tool["inputSchema"]["type"], "object");
            for name in tool["inputSchema"]["required"].as_array().unwrap() {
                assert!(!tool["inputSchema"]["properties"][name.as_str().unwrap()].is_null());
            }
        }
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), 16);
    }

    #[test]
    fn descriptions_can_be_applied_again() {
        let mut figure = Character::default();
        figure.randomize(&[Region::BODY, Region::FACE].concat(), 7);
        figure.randomize_look(7);
        figure.randomize_outfit(7);
        let described = describe(&figure);
        let changes = described.as_object().unwrap();
        assert_eq!(file::update(&Character::default(), changes), Ok(figure));
        assert_eq!(describe(&Character::default())["values"], json!({}));
    }

    #[test]
    fn paths_are_checked() {
        let target = |path: &str, overwrite: bool| {
            let map = json!({ "path": path, "overwrite": overwrite });
            Arguments(map.as_object().unwrap()).target("glb")
        };
        let folder = std::env::temp_dir().join(format!("konutra3d-agent-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let path = folder.join("a.glb");
        let name = path.to_str().unwrap();
        assert_eq!(target(name, false), Ok(path.clone()));
        std::fs::write(&path, "").unwrap();
        assert!(target(name, false).is_err());
        assert!(target(name, true).is_ok());
        for bad in ["a.glb", "/tmp/a", "/tmp/a.sh", "/tmp/.glb"] {
            assert!(target(bad, true).is_err(), "{bad}");
        }
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
