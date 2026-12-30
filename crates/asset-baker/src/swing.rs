//! Lets skirts follow the legs just enough that these do not poke through when
//! the figure walks and runs, and hides skin that would pass other clothes.

use crate::rig::{Influences, strongest};
use character_core::{
    BaseMesh, Character, Morpher,
    animation::{Animator, Motion, Pose},
    mesh::bounds,
    morph::Figure,
    skeleton::{Skeleton, Weights},
    wardrobe::GarmentMesh,
};
use std::collections::{BTreeSet, HashMap};

const PHASES: usize = 12;
const ROUNDS: usize = 20;
/// How much more a spot follows the leg after each round.
const STEP: f32 = 0.12;
/// Where this is not enough, the skirt gets wider: by this share of what is
/// missing after each round, and by this much at most.
const WIDEN: f32 = 0.3;
/// Positions this close to each other belong together.
const SEAM: f32 = 0.001;
const WIDEST: f32 = 0.05;
/// A leg is searched this far outside of the skirt, in metres.
const DEPTH: f32 = 0.1;
/// Legs of other figures may be this much thicker.
const MARGIN: f32 = 0.006;
const CELL: f32 = 0.04;
/// Something in front of the leg this close hides it.
const FRONT: f32 = 0.15;
/// Legs reach up to here and this far to the sides.
const LEGS: [f32; 2] = [0.85, 0.25];

/// Skin this close to the visible part of the body only gives way, the rest is
/// hidden as well.
const EDGE: f32 = 0.01;
/// How far it gives way at most, also relative to the way to the visible part.
const DEEPEST: f32 = 0.028;
const STEEPEST: f32 = 2.5;

/// A figure and how it is posed while it moves.
pub struct Mover {
    figure: Figure,
    poses: Vec<Pose>,
}

impl Mover {
    pub fn new(morpher: &Morpher, character: &Character, motions: &[Motion]) -> Self {
        let figure = morpher.figure(character);
        let animator = Animator::new(morpher.skeleton(), &figure.joints, character);
        let moments = motions
            .iter()
            .flat_map(|&motion| (0..PHASES).map(move |i| (motion, i as f32 / PHASES as f32)));
        let poses = moments.map(|(motion, phase)| animator.pose(motion, phase));
        Self {
            poses: poses.collect(),
            figure,
        }
    }
}

/// Hides skin that passes a close garment in motion. Next to the visible part it
/// gives way instead, so that no gap opens. `border` is the way along the skin to
/// that part. Returns how many spots poked through before and after.
pub fn hide(
    garment: &mut GarmentMesh,
    movers: &[Mover],
    base: &BaseMesh,
    skeleton: &Skeleton,
    border: &[f32],
) -> [usize; 2] {
    let mesh = &garment.mesh;
    let triangles: Vec<[usize; 3]> = mesh
        .triangles
        .iter()
        .map(|t| t.map(|v| mesh.vertices[v as usize].position as usize))
        .collect();
    let mut hidden = vec![false; border.len()];
    let mut tucks = vec![0.0f32; border.len()];
    for &i in &garment.hides {
        hidden[usize::from(i)] = true;
    }
    for &(i, amount) in &garment.tucks {
        tucks[usize::from(i)] = amount;
    }
    let mut before = None;
    loop {
        let spots = spots(base, &hidden, border);
        let hits: Vec<Vec<Hit>> = std::thread::scope(|scope| {
            let (garment, triangles, spots, tucks) = (&*garment, &triangles, &spots, &tucks);
            let tasks = movers.iter().map(|mover| {
                scope.spawn(move || {
                    let figure = &mover.figure;
                    let fitted = garment.fit(figure);
                    let pairs = figure.positions.iter().zip(&figure.normals).zip(tucks);
                    let skin: Vec<[f32; 3]> = pairs
                        .map(|((p, n), tuck)| std::array::from_fn(|x| p[x] - n[x] * tuck))
                        .collect();
                    let poses = mover.poses.iter().flat_map(|pose| {
                        let positions = pose.skin(&skeleton.weights, &skin);
                        let normals = base.normals(&positions);
                        let body: Vec<_> = spots
                            .iter()
                            .map(|ids| (middle(ids, &positions), middle(ids, &normals)))
                            .collect();
                        poking(&body, triangles, &pose.skin(&garment.weights, &fitted))
                    });
                    // Farther away it is another part of the body.
                    poses.filter(|hit| hit.depth < DEEPEST).collect()
                })
            });
            let tasks: Vec<_> = tasks.collect();
            let results = tasks.into_iter().map(|task| task.join());
            results.map(|hits| hits.expect("no panic")).collect()
        });
        let count = hits.iter().map(Vec::len).sum();
        let mut changed = false;
        let mut deepest = HashMap::new();
        for hit in hits.iter().flatten() {
            for &i in &spots[hit.leg] {
                let depth = deepest.entry(i).or_insert(0.0f32);
                *depth = depth.max(hit.depth);
            }
        }
        for (i, depth) in deepest {
            if border[i] > EDGE && !hidden[i] {
                hidden[i] = true;
                changed = true;
            }
            // Triangles at the edge of the hidden skin are still drawn.
            let most = DEEPEST.min(border[i] * STEEPEST);
            let amount = (tucks[i] + depth + 0.001).min(most).max(tucks[i]);
            changed |= amount > tucks[i];
            tucks[i] = amount;
        }
        let first = *before.get_or_insert(count);
        if !changed {
            let all = 0..border.len();
            let ids = all.clone().filter(|&i| hidden[i]);
            garment.hides = ids.map(|i| i as u16).collect();
            let deep = all.filter(|&i| tucks[i] > 0.0);
            garment.tucks = deep.map(|i| (i as u16, tucks[i])).collect();
            return [first, count];
        }
    }
}

/// Covered skin that is still drawn: corners, edges and middles of its triangles.
fn spots(base: &BaseMesh, hidden: &[bool], border: &[f32]) -> Vec<Vec<usize>> {
    let mut spots = BTreeSet::new();
    for triangle in &base.triangles {
        let mut ids = triangle.map(|v| base.vertices[v as usize].position as usize);
        ids.sort_unstable();
        let covered = |&i: &usize| border[i] > 0.0 && border[i].is_finite();
        if ids.iter().all(|&i| hidden[i]) || !ids.iter().any(covered) {
            continue;
        }
        let [a, b, c] = ids;
        let all = [
            vec![a],
            vec![b],
            vec![c],
            vec![a, b],
            vec![b, c],
            vec![a, c],
            vec![a, b, c],
        ];
        spots.extend(all.into_iter().filter(|spot| spot.iter().all(covered)));
    }
    spots.into_iter().collect()
}

fn middle(ids: &[usize], values: &[[f32; 3]]) -> [f32; 3] {
    let sum = ids.iter().fold([0.0; 3], |sum, &i| add(sum, values[i]));
    sum.map(|x| x / ids.len() as f32)
}

/// Returns how many spots poked through before and after. Skin that the garment
/// hides does not count.
pub fn settle(
    garment: &mut GarmentMesh,
    movers: &[Mover],
    base: &BaseMesh,
    helpers: &[[f32; 3]],
    skeleton: &Skeleton,
) -> [usize; 2] {
    let part = base.parts.iter().find(|part| part.name == "body");
    let mut legs = vec![false; base.positions.len()];
    if let Some(part) = part {
        let first = part.first_triangle as usize;
        for triangle in &base.triangles[first..first + part.triangle_count as usize] {
            for v in triangle {
                let id = base.vertices[*v as usize].position as usize;
                let [x, y, _] = base.positions[id];
                let hidden = garment.hides.contains(&(id as u16));
                legs[id] = !hidden && y < LEGS[0] && x.abs() < LEGS[1];
            }
        }
    }
    let legs: Vec<usize> = (0..legs.len()).filter(|&i| legs[i]).collect();
    let moments: Vec<(usize, &Pose)> = (0..movers.len())
        .flat_map(|i| movers[i].poses.iter().map(move |pose| (i, pose)))
        .collect();
    let bodies: Vec<_> = moments
        .iter()
        .map(|&(mover, pose)| {
            let positions = pose.skin(&skeleton.weights, &movers[mover].figure.positions);
            let normals = base.normals(&positions);
            let spots = legs.iter().map(|&i| {
                let (p, normal) = (positions[i], normals[i]);
                (std::array::from_fn(|x| p[x] + normal[x] * MARGIN), normal)
            });
            spots.collect::<Vec<_>>()
        })
        .collect();
    let fitted: Vec<_> = movers
        .iter()
        .map(|mover| garment.fit(&mover.figure))
        .collect();

    let mesh = &garment.mesh;
    let triangles: Vec<[usize; 3]> = mesh
        .triangles
        .iter()
        .map(|t| t.map(|v| mesh.vertices[v as usize].position as usize))
        .collect();
    // Edges of cloth that meet at a seam stay together.
    let mut seams = HashMap::new();
    let same: Vec<usize> = (0..mesh.positions.len())
        .map(|i| {
            let spot = mesh.positions[i].map(|x| (x / SEAM).round() as i32);
            *seams.entry(spot).or_insert(i)
        })
        .collect();
    let mut neighbours = vec![Vec::new(); mesh.positions.len()];
    for [a, b, c] in triangles.iter().map(|t| t.map(|i| same[i])) {
        for (from, to) in [(a, b), (b, c), (c, a)] {
            neighbours[from].push(to);
            neighbours[to].push(from);
        }
    }

    // Without small folds, so that the hem stays even.
    let mut outwards = mesh.normals(&mesh.positions);
    for _ in 0..12 {
        let last = outwards.clone();
        for (normal, beside) in outwards.iter_mut().zip(&neighbours) {
            for n in beside {
                *normal = std::array::from_fn(|x| normal[x] + last[*n][x]);
            }
            let length = dot(*normal, *normal).sqrt().max(1e-6);
            *normal = normal.map(|x| x / length);
        }
    }

    let soft = garment.weights.clone();
    let mut follow = vec![0.0f32; soft.len()];
    let mut before = None;
    // How strongly each spot follows which bones of the legs.
    let mut close: Vec<Influences> = vec![Vec::new(); soft.len()];
    let mut wider = vec![0.0f32; soft.len()];
    let mut best = (usize::MAX, soft.clone(), vec![[0.0; 3]; soft.len()]);
    for round in 0..=ROUNDS {
        let shares = even(&smooth(&follow, &neighbours), &neighbours);
        let weights = mix(&soft, &spread(&close, &neighbours), &shares);
        let weights: Vec<_> = same.iter().map(|&i| weights[i]).collect();
        let push = even(&smooth(&wider, &neighbours), &neighbours);
        let push: Vec<[f32; 3]> = same
            .iter()
            .map(|&i| outwards[i].map(|x| x * push[i]))
            .collect();
        let rests: Vec<Vec<[f32; 3]>> = fitted
            .iter()
            .map(|fitted| {
                fitted
                    .iter()
                    .zip(&push)
                    .map(|(p, push)| add(*p, *push))
                    .collect()
            })
            .collect();
        let hits: Vec<Vec<Hit>> = std::thread::scope(|scope| {
            let tasks: Vec<_> = moments
                .iter()
                .zip(&bodies)
                .map(|(&(mover, pose), body)| {
                    let (weights, triangles, rest) = (&weights, &triangles, &rests[mover]);
                    scope.spawn(move || {
                        let positions = pose.skin(weights, rest);
                        poking(body, triangles, &positions)
                    })
                })
                .collect();
            let results = tasks.into_iter().map(|task| task.join());
            results.map(|hits| hits.expect("no panic")).collect()
        });
        let count = hits.iter().map(Vec::len).sum();
        before.get_or_insert(count);
        if count < best.0 {
            best = (count, weights, push);
        }
        if count == 0 || round == ROUNDS {
            break;
        }
        let mut missing = vec![0.0f32; follow.len()];
        for hit in hits.iter().flatten() {
            let leg = skeleton.weights[legs[hit.leg]];
            for v in triangles[hit.triangle].map(|i| same[i]) {
                missing[v] = missing[v].max(hit.depth + 0.002);
                for (bone, weight) in leg.bones.into_iter().zip(leg.weights) {
                    match close[v].iter_mut().find(|(other, _)| *other == bone) {
                        Some((_, sum)) => *sum += weight,
                        None => close[v].push((bone, weight)),
                    }
                }
            }
        }
        for (i, missing) in missing.into_iter().enumerate().filter(|(_, m)| *m > 0.0) {
            follow[i] = (follow[i] + STEP).min(1.0);
            wider[i] = (wider[i] + missing * WIDEN).min(WIDEST);
        }
    }
    let before = before.unwrap_or(0);
    if 2 * best.0 > before {
        // Deep pleats only look like legs outside of the skirt.
        return [before; 2];
    }
    let anchors = [base.positions.as_slice(), helpers].concat();
    let spans = garment.spans.map(|span| span.map(usize::from));
    let sizes: [f32; 3] = std::array::from_fn(|axis| {
        (anchors[spans[axis][0]][axis] - anchors[spans[axis][1]][axis]).abs()
    });
    for (i, push) in best.2.iter().enumerate() {
        for axis in 0..3 {
            garment.fits[i].offset[axis] += push[axis] / sizes[axis];
            garment.mesh.positions[i][axis] += push[axis];
        }
    }
    garment.weights = best.1;
    [before, best.0]
}

/// Spreads to the surroundings without getting less anywhere.
fn smooth(follow: &[f32], neighbours: &[Vec<usize>]) -> Vec<f32> {
    let mut result = follow.to_vec();
    for _ in 0..12 {
        let last = result.clone();
        for ((result, &least), beside) in result.iter_mut().zip(follow).zip(neighbours) {
            let mean = beside.iter().map(|&n| last[n]).sum::<f32>() / beside.len().max(1) as f32;
            *result = mean.max(least);
        }
    }
    result
}

/// Gives spots that no leg has touched the bones of those around them.
fn spread(close: &[Influences], neighbours: &[Vec<usize>]) -> Vec<Influences> {
    let normal = |influences: &Influences| {
        let sum: f32 = influences.iter().map(|(_, weight)| weight).sum();
        let shares = influences
            .iter()
            .map(|&(bone, weight)| (bone, weight / sum));
        shares.collect::<Influences>()
    };
    let mut result: Vec<Influences> = close.iter().map(normal).collect();
    for _ in 0..12 {
        let last = result.clone();
        for (result, beside) in result.iter_mut().zip(neighbours) {
            for &(bone, weight) in beside.iter().flat_map(|&n| &last[n]) {
                let weight = weight / beside.len() as f32;
                match result.iter_mut().find(|(other, _)| *other == bone) {
                    Some((_, sum)) => *sum += weight,
                    None => result.push((bone, weight)),
                }
            }
            *result = normal(result);
        }
    }
    result
}

/// A leg that has passed a triangle of the garment from the inside.
#[derive(Debug, PartialEq)]
struct Hit {
    leg: usize,
    triangle: usize,
    depth: f32,
}

/// Averages neighbouring spots.
fn even(values: &[f32], neighbours: &[Vec<usize>]) -> Vec<f32> {
    let mut result = values.to_vec();
    for _ in 0..12 {
        let last = result.clone();
        for (result, beside) in result.iter_mut().zip(neighbours) {
            let mean = beside.iter().map(|&n| last[n]).sum::<f32>() / beside.len().max(1) as f32;
            *result = (*result + mean) / 2.0;
        }
    }
    result
}

fn mix(soft: &[Weights], close: &[Influences], follow: &[f32]) -> Vec<Weights> {
    let points = soft.iter().zip(close).zip(follow);
    points
        .map(|((soft, close), &share)| {
            let share = if close.is_empty() { 0.0 } else { share };
            let soft = soft.bones.iter().zip(soft.weights);
            let mut mixed: Influences = soft.map(|(&b, w)| (b, w * (1.0 - share))).collect();
            for &(bone, weight) in close {
                let weight = weight * share;
                match mixed.iter_mut().find(|(other, _)| *other == bone) {
                    Some((_, sum)) => *sum += weight,
                    None => mixed.push((bone, weight)),
                }
            }
            strongest(mixed).expect("a share is always left")
        })
        .collect()
}

fn poking(
    body: &[([f32; 3], [f32; 3])],
    triangles: &[[usize; 3]],
    positions: &[[f32; 3]],
) -> Vec<Hit> {
    let shapes: Vec<_> = triangles
        .iter()
        .map(|t| {
            let [a, b, c] = t.map(|p| positions[p]);
            let (e1, e2) = (sub(b, a), sub(c, a));
            let radius = dot(e1, e1).max(dot(e2, e2)).sqrt();
            (a, e1, e2, cross(e1, e2), radius)
        })
        .collect();
    // Triangles by the cells of a grid that they touch.
    let cell = |p: [f32; 3]| p.map(|x| (x / CELL).floor() as i32);
    let mut grid: HashMap<[i32; 3], Vec<usize>> = HashMap::new();
    for (id, &(a, e1, e2, ..)) in shapes.iter().enumerate() {
        let corners = [a, add(a, e1), add(a, e2)];
        let (low, high) = bounds(&corners);
        let (low, high) = (cell(low), cell(high));
        for x in low[0]..=high[0] {
            for y in low[1]..=high[1] {
                for z in low[2]..=high[2] {
                    grid.entry([x, y, z]).or_default().push(id);
                }
            }
        }
    }
    let mut hits = Vec::new();
    for (leg, &(from, normal)) in body.iter().enumerate() {
        let mut nearest = (DEPTH, None);
        let mut hidden = false;
        let steps = ((DEPTH + FRONT) / (CELL / 4.0)) as i32;
        let mut cells: Vec<_> = (0..=steps)
            .map(|i| i as f32 * CELL / 4.0 - DEPTH)
            .map(|way| cell(std::array::from_fn(|x| from[x] + normal[x] * way)))
            .collect();
        cells.dedup();
        for id in cells.iter().filter_map(|cell| grid.get(cell)).flatten() {
            let (a, e1, e2, facing, radius) = shapes[*id];
            let way = sub(from, a);
            if dot(way, way) > (FRONT + radius).powi(2) || dot(facing, normal) <= 0.0 {
                continue;
            }
            // Positive where the leg is outside.
            let distance = dot(way, facing) / dot(normal, facing);
            if distance <= -FRONT || distance >= nearest.0 {
                continue;
            }
            let at: [f32; 3] = std::array::from_fn(|i| way[i] - normal[i] * distance);
            let size = dot(facing, facing);
            let u = dot(cross(at, e2), facing) / size;
            let v = dot(cross(e1, at), facing) / size;
            if u < 0.0 || v < 0.0 || u + v > 1.0 {
                continue;
            }
            if distance < 0.0 {
                hidden = true;
                break;
            }
            nearest = (distance, Some(*id));
        }
        if let (false, (depth, Some(triangle))) = (hidden, nearest) {
            hits.push(Hit {
                leg,
                triangle,
                depth,
            });
        }
    }
    hits
}

fn add(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    std::array::from_fn(|i| a[i] + b[i])
}

fn sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    std::array::from_fn(|i| a[i] - b[i])
}

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    (0..3).map(|i| a[i] * b[i]).sum()
}

fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_what_is_outside() {
        let positions = [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]];
        let front = [0.0, 0.0, 1.0];
        let at = |z: f32| poking(&[([0.2, 0.2, z], front)], &[[0, 1, 2]], &positions);
        assert_eq!(at(0.05).len(), 1);
        assert!((at(0.05)[0].depth - 0.05).abs() < 1e-6);
        assert!(at(-0.05).is_empty());
        assert!(at(0.5).is_empty());
        // The calf does not count at the front of the skirt.
        let calf = [([0.2, 0.2, 0.05], [0.0, 0.0, -1.0])];
        assert!(poking(&calf, &[[0, 1, 2]], &positions).is_empty());
    }
}
