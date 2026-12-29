//! Shell preparation and cloth conversion.

use std::collections::{BTreeSet, HashMap};

use glam::Vec3;

use crate::mesh::ops::OpError;
use crate::mesh::triangulate::triangulate_into;
use crate::mesh::{FaceId, Mesh, Polys, Selection, validate};

/// Hard cap on the number of triangles made by conversion.
const MAX_TRIANGLES: usize = 20_000;

/// Convert open shell islands into a refined cloth triangle mesh.
///
/// When `selected` names faces, the open islands that hold them are converted;
/// otherwise every open island is converted. Closed islands stay as they are,
/// so they can be the objects the cloth rests on. The result selects the new
/// cloth faces.
pub fn convert(
    mesh: &mut Mesh,
    selected: &Selection,
    resolution: f32,
) -> Result<Selection, OpError> {
    if mesh.is_empty() {
        return Err(OpError::Unsupported("there is no shell to convert"));
    }
    if !resolution.is_finite() || resolution <= 0.0 {
        return Err(OpError::Unsupported(
            "the cloth resolution must be greater than zero",
        ));
    }
    let resolution = resolution.clamp(0.05, 2.0);

    let islands = islands(mesh);
    let chosen: Vec<&BTreeSet<FaceId>> = if selected.faces.is_empty() {
        islands
            .iter()
            .filter(|(_, open)| *open)
            .map(|(f, _)| f)
            .collect()
    } else {
        let picked: Vec<&BTreeSet<FaceId>> = islands
            .iter()
            .filter(|(faces, open)| *open && faces.iter().any(|f| selected.faces.contains(f)))
            .map(|(f, _)| f)
            .collect();
        if picked.is_empty() {
            return Err(OpError::Unsupported(
                "the selection is not an open shell; remove a face to make an opening",
            ));
        }
        picked
    };
    if chosen.is_empty() {
        return Err(OpError::Unsupported(
            "there is no open shell; remove a face to make an opening",
        ));
    }

    let cloth_faces: BTreeSet<FaceId> = chosen.iter().flat_map(|f| f.iter().copied()).collect();
    let mut positions: Vec<Vec3> = mesh.positions().collect();
    let original = mesh.to_polys();

    // Triangulate every cloth face on the original vertex indices. New points
    // are only made by edge splits below, so shared edges stay shared.
    let mut cloth_tris: Vec<[u32; 3]> = Vec::new();
    for (face, corners) in original.faces.iter().enumerate() {
        if !cloth_faces.contains(&FaceId::new(face as u32)) {
            continue;
        }
        triangulate_into(&positions, corners, &mut cloth_tris)?;
    }

    // Split every edge that is longer than the wanted cloth edge. Splitting the
    // same edge on both sides keeps the shell free of T-junctions.
    for _ in 0..10 {
        let limit2 = resolution * resolution;
        let mut marked: BTreeSet<(u32, u32)> = BTreeSet::new();
        for &[a, b, c] in &cloth_tris {
            for (u, v) in [(a, b), (b, c), (c, a)] {
                if positions[u as usize].distance_squared(positions[v as usize]) > limit2 {
                    marked.insert(key(u, v));
                }
            }
        }
        if marked.is_empty() {
            break;
        }
        if cloth_tris.len() * 2 > MAX_TRIANGLES {
            return Err(OpError::Unsupported(
                "the cloth resolution is too fine for this shell",
            ));
        }
        let mut mid: HashMap<(u32, u32), u32> = HashMap::new();
        for &(a, b) in &marked {
            let at = (positions[a as usize] + positions[b as usize]) * 0.5;
            let index = positions.len() as u32;
            positions.push(at);
            mid.insert((a, b), index);
        }
        let mut next: Vec<[u32; 3]> = Vec::with_capacity(cloth_tris.len() * 2);
        for &[a, b, c] in &cloth_tris {
            let ab = marked.contains(&key(a, b));
            let bc = marked.contains(&key(b, c));
            let ca = marked.contains(&key(c, a));
            let get = |a, b| mid[&key(a, b)];
            match (ab, bc, ca) {
                (false, false, false) => next.push([a, b, c]),
                (true, false, false) => {
                    let mab = get(a, b);
                    next.push([a, mab, c]);
                    next.push([mab, b, c]);
                }
                (false, true, false) => {
                    let mbc = get(b, c);
                    next.push([a, b, mbc]);
                    next.push([a, mbc, c]);
                }
                (false, false, true) => {
                    let mca = get(c, a);
                    next.push([a, b, mca]);
                    next.push([b, c, mca]);
                }
                (true, true, false) => {
                    let (mab, mbc) = (get(a, b), get(b, c));
                    next.push([mab, b, mbc]);
                    next.push([a, mab, mbc]);
                    next.push([a, mbc, c]);
                }
                (false, true, true) => {
                    let (mbc, mca) = (get(b, c), get(c, a));
                    next.push([a, b, mbc]);
                    next.push([a, mbc, mca]);
                    next.push([mca, mbc, c]);
                }
                (true, false, true) => {
                    let (mca, mab) = (get(c, a), get(a, b));
                    next.push([b, c, mca]);
                    next.push([b, mca, mab]);
                    next.push([mab, mca, a]);
                }
                (true, true, true) => {
                    let (mab, mbc, mca) = (get(a, b), get(b, c), get(c, a));
                    next.push([a, mab, mca]);
                    next.push([mab, b, mbc]);
                    next.push([mca, mbc, c]);
                    next.push([mab, mbc, mca]);
                }
            }
        }
        if next.len() > MAX_TRIANGLES {
            return Err(OpError::Unsupported(
                "the cloth resolution is too fine for this shell",
            ));
        }
        cloth_tris = next;
    }

    // Keep the untouched faces in their order, then add the cloth triangles.
    let mut polys = Polys::new(positions, Vec::new());
    for (face, corners) in original.faces.iter().enumerate() {
        if !cloth_faces.contains(&FaceId::new(face as u32)) {
            polys.faces.push(corners.clone());
        }
    }
    let first = polys.faces.len();
    polys.faces.extend(cloth_tris.iter().map(|t| t.to_vec()));
    polys.compact();
    let built = polys.to_mesh()?;
    let report = validate::check(&built);
    if !report.is_ok() {
        return Err(OpError::Unsupported("the cloth mesh is not valid"));
    }
    *mesh = built;
    let count = polys.faces.len() - first;
    Ok(Selection::faces(
        (first..first + count).map(|i| FaceId::new(i as u32)),
    ))
}

fn key(a: u32, b: u32) -> (u32, u32) {
    (a.min(b), a.max(b))
}

fn face_touches_boundary(mesh: &Mesh, face: FaceId) -> bool {
    let start = mesh.face_he(face);
    let mut cur = start;
    loop {
        if mesh.he_twin(cur).is_none() {
            return true;
        }
        cur = mesh.he_next(cur);
        if cur == start {
            return false;
        }
    }
}

/// Connected face islands, each with `true` when it has a boundary edge.
pub(super) fn islands(mesh: &Mesh) -> Vec<(BTreeSet<FaceId>, bool)> {
    let mut seen = BTreeSet::new();
    let mut out = Vec::new();
    for f in 0..mesh.face_count() {
        let face = FaceId::new(f as u32);
        if seen.contains(&face) {
            continue;
        }
        let faces = Selection::linked_faces(mesh, face);
        seen.extend(faces.iter().copied());
        let open = faces.iter().any(|f| face_touches_boundary(mesh, *f));
        out.push((faces, open));
    }
    out
}
