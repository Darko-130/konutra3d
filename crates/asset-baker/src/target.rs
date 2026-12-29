//! Reads MakeHuman's `.target` files: one position index and offset per line.

use crate::obj::{METRES_PER_UNIT, PositionIds, numbers};
use character_core::morph::{Delta, Target};
use std::collections::HashMap;

/// Offset in metres for each position in `base.obj`.
pub type Offsets = HashMap<usize, [f32; 3]>;

pub fn parse(name: &str, source: &str) -> Result<Offsets, String> {
    let mut offsets = Offsets::new();
    for (index, line) in source.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let error = || format!("{name}, line {}: invalid", index + 1);
        let (point, offset) = line.split_once(char::is_whitespace).ok_or_else(error)?;
        let point: usize = point.parse().map_err(|_| error())?;
        let offset: [f32; 3] = numbers(offset.split_whitespace()).ok_or_else(error)?;
        offsets.insert(point, offset.map(|x| x * METRES_PER_UNIT));
    }
    Ok(offsets)
}

/// Keeps only positions of the mesh and drops the helper geometry.
pub fn for_mesh(name: &str, offsets: &Offsets, ids: &PositionIds) -> Result<Target, String> {
    let moved = offsets
        .iter()
        .filter_map(|(point, &offset)| Some((*ids.get(point)?, offset)))
        .map(|(id, offset)| Ok((u16::try_from(id).map_err(|_| "too many positions")?, offset)))
        .collect::<Result<Vec<_>, String>>()?;
    Ok(pack(name, moved))
}

/// Packs offsets into 16-bit numbers to save space.
pub fn pack(name: &str, mut offsets: Vec<(u16, [f32; 3])>) -> Target {
    offsets.sort_by_key(|(id, _)| *id);
    let largest = offsets
        .iter()
        .flat_map(|(_, offset)| offset)
        .fold(0.0f32, |max, x| max.max(x.abs()));
    let scale = largest / f32::from(i16::MAX);
    let deltas = offsets
        .into_iter()
        .map(|(position, offset)| Delta {
            position,
            offset: offset.map(|x| {
                if scale > 0.0 {
                    (x / scale).round() as i16
                } else {
                    0
                }
            }),
        })
        .filter(|delta| delta.offset != [0; 3])
        .collect();
    Target {
        name: name.to_owned(),
        scale,
        deltas,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_points_and_keeps_precision() {
        let ids = PositionIds::from([(5, 0), (9, 1)]);
        let offsets = parse("t", "# comment\n9 0 1 -2\n7 9 9 9\n5 .5 0 0\n").unwrap();
        let target = for_mesh("t", &offsets, &ids).unwrap();
        assert_eq!(target.deltas.len(), 2);
        let metres = target.deltas[1].offset.map(|x| f32::from(x) * target.scale);
        assert_eq!(target.deltas[1].position, 1);
        assert!((metres[1] - 0.1).abs() < 1e-5 && (metres[2] + 0.2).abs() < 1e-5);
        assert!(parse("t", "1 2 x 3").unwrap_err().contains("line 1"));
    }
}
