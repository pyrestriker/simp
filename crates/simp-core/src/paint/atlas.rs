//! Atlas packing helpers for faces added to an existing paint atlas.

use glam::Vec3;

use super::PADDING_PX;

/// Pick a free square cell size and margin that fits `face_count` new faces
/// in the atlas. Tries margins from the full 2x bleed padding (8 px) down to
/// 0, taking a large cell (from the free-area bound down in 10% steps) at the
/// first margin that fits; a 2x2 px or larger cell wins over a 1x1 px cell at
/// a tighter margin, and the highest-margin 1x1 px result is kept as fallback.
pub(super) fn allocate_new_face_cells(
    coverage: &[u8],
    res: usize,
    face_count: usize,
) -> Result<(usize, Vec<(usize, usize)>), String> {
    let margins = [(PADDING_PX * 2) as usize, PADDING_PX as usize, 2, 1, 0];
    let mut single_texel_fallback = None;
    for margin in margins {
        let blocked = dilate_coverage(coverage, res, margin);
        let free = blocked.iter().filter(|value| **value == 0).count();
        if free < face_count {
            continue;
        }
        let Some(single) = pack_face_cells(&blocked, res, 1, margin, face_count) else {
            continue;
        };
        let upper = floor_sqrt(free / face_count).min(res).max(1);
        let mut cell = upper;
        let placements = loop {
            if cell == 1 {
                break Some(single.clone());
            }
            if let Some(found) = pack_face_cells(&blocked, res, cell, margin, face_count) {
                break Some(found);
            }
            let step = (cell / 10).max(1);
            cell = cell.saturating_sub(step).max(1);
        };
        let Some(placements) = placements else {
            continue;
        };
        if cell >= 2 {
            return Ok((cell, placements));
        }
        if single_texel_fallback.is_none() {
            single_texel_fallback = Some((cell, placements));
        }
    }
    if let Some(found) = single_texel_fallback {
        return Ok(found);
    }
    Err("the paint atlas has no free texels for the new faces; use a higher paint resolution or unwrap again".into())
}

fn floor_sqrt(value: usize) -> usize {
    let mut root = (value as f64).sqrt() as usize;
    while (root + 1).saturating_mul(root + 1) <= value {
        root += 1;
    }
    while root.saturating_mul(root) > value {
        root -= 1;
    }
    root
}

/// Mark every texel within `margin` steps of a covered texel.
fn dilate_coverage(coverage: &[u8], res: usize, margin: usize) -> Vec<u8> {
    if margin == 0 {
        return coverage.iter().map(|value| u8::from(*value != 0)).collect();
    }
    let mut horizontal = vec![0u8; res * res];
    let last = margin.min(res - 1);
    for y in 0..res {
        let row = &coverage[y * res..(y + 1) * res];
        let mut count = 0usize;
        for value in &row[..=last] {
            count += usize::from(*value != 0);
        }
        for x in 0..res {
            if x > 0 {
                let add = x + margin;
                if add < res {
                    count += usize::from(row[add] != 0);
                }
                let remove = x as isize - margin as isize - 1;
                if remove >= 0 {
                    count -= usize::from(row[remove as usize] != 0);
                }
            }
            horizontal[y * res + x] = u8::from(count > 0);
        }
    }
    let mut blocked = vec![0u8; res * res];
    for x in 0..res {
        let mut count = 0usize;
        for y in 0..=last {
            count += usize::from(horizontal[y * res + x] != 0);
        }
        for y in 0..res {
            if y > 0 {
                let add = y + margin;
                if add < res {
                    count += usize::from(horizontal[add * res + x] != 0);
                }
                let remove = y as isize - margin as isize - 1;
                if remove >= 0 {
                    count -= usize::from(horizontal[remove as usize * res + x] != 0);
                }
            }
            blocked[y * res + x] = u8::from(count > 0);
        }
    }
    blocked
}

/// Scan rows bottom-up and place `count` non-overlapping `cell` squares in
/// free blocks, keeping `gap` texels between new cells and from old charts.
fn pack_face_cells(
    blocked: &[u8],
    res: usize,
    cell: usize,
    gap: usize,
    count: usize,
) -> Option<Vec<(usize, usize)>> {
    if count == 0 {
        return Some(Vec::new());
    }
    if cell == 0 || cell > res {
        return None;
    }
    let mut occupied = blocked.to_vec();
    let mut up = vec![0usize; res];
    let mut placements = Vec::with_capacity(count);
    for y in 0..res {
        for x in 0..res {
            if occupied[y * res + x] != 0 {
                up[x] = 0;
            } else {
                up[x] += 1;
            }
        }
        let mut x = 0;
        while x < res {
            if up[x] < cell {
                x += 1;
                continue;
            }
            let start = x;
            while x < res && up[x] >= cell {
                x += 1;
            }
            let end = x;
            let mut px = start;
            while px + cell <= end {
                if placements.len() == count {
                    return Some(placements);
                }
                placements.push((px, y + 1 - cell));
                let x0 = px.saturating_sub(gap);
                let x1 = (px + cell - 1 + gap).min(res - 1);
                for xx in x0..=x1 {
                    occupied[y * res + xx] = 1;
                    up[xx] = 0;
                }
                let last_blocked_row = (y + gap).min(res - 1);
                for yy in (y + 1)..=last_blocked_row {
                    for xx in x0..=x1 {
                        occupied[yy * res + xx] = 1;
                    }
                }
                px += cell + gap;
            }
        }
        if placements.len() == count {
            return Some(placements);
        }
    }
    None
}

/// Project one face onto its own plane and fit the shape into the square
/// atlas cell at `(cell_x, cell_y)`, keeping its aspect ratio.
pub(super) fn face_chart_uvs(
    points: &[Vec3],
    cell_x: usize,
    cell_y: usize,
    cell: usize,
    res: usize,
) -> Vec<[f32; 2]> {
    let count = points.len();
    if count == 0 {
        return Vec::new();
    }
    let mut normal = Vec3::ZERO;
    for index in 0..count {
        let a = points[index];
        let b = points[(index + 1) % count];
        normal.x += (a.y - b.y) * (a.z + b.z);
        normal.y += (a.z - b.z) * (a.x + b.x);
        normal.z += (a.x - b.x) * (a.y + b.y);
    }
    let ring = |count: usize| -> (Vec<f32>, Vec<f32>) {
        (0..count)
            .map(|index| {
                let angle = std::f32::consts::TAU * index as f32 / count as f32;
                (0.5 + 0.5 * angle.cos(), 0.5 + 0.5 * angle.sin())
            })
            .unzip()
    };
    let projected = if normal.length_squared() > 1e-20 {
        let unit = normal.normalize();
        let mut tangent = Vec3::ZERO;
        let mut longest = 0.0f32;
        for index in 0..count {
            let edge = points[(index + 1) % count] - points[index];
            let flat = edge - unit * edge.dot(unit);
            let length = flat.length_squared();
            if length > longest {
                longest = length;
                tangent = flat;
            }
        }
        if longest > 1e-20 {
            let tangent = tangent.normalize();
            let bitangent = unit.cross(tangent);
            let origin = points[0];
            let mut us = Vec::with_capacity(count);
            let mut vs = Vec::with_capacity(count);
            for point in points {
                let delta = *point - origin;
                us.push(delta.dot(tangent));
                vs.push(delta.dot(bitangent));
            }
            (us, vs)
        } else {
            ring(count)
        }
    } else {
        ring(count)
    };
    let (us, vs) = projected;
    let min_u = us.iter().copied().fold(f32::INFINITY, f32::min);
    let max_u = us.iter().copied().fold(f32::NEG_INFINITY, f32::max);
    let min_v = vs.iter().copied().fold(f32::INFINITY, f32::min);
    let max_v = vs.iter().copied().fold(f32::NEG_INFINITY, f32::max);
    let span_u = (max_u - min_u).max(0.0);
    let span_v = (max_v - min_v).max(0.0);
    let span = span_u.max(span_v);
    let scale = if span > 1e-12 { 1.0 / span } else { 1.0 };
    let offset_u = ((1.0 - span_u * scale) * 0.5).max(0.0);
    let offset_v = ((1.0 - span_v * scale) * 0.5).max(0.0);
    let inv = 1.0 / res as f32;
    us.iter()
        .zip(vs.iter())
        .map(|(u, v)| {
            let u = (offset_u + (*u - min_u) * scale).clamp(0.0, 1.0);
            let v = (offset_v + (*v - min_v) * scale).clamp(0.0, 1.0);
            [
                (cell_x as f32 + u * cell as f32) * inv,
                (cell_y as f32 + v * cell as f32) * inv,
            ]
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use glam::Vec3;

    use super::face_chart_uvs;
    use crate::paint::{UvLayout, rasterize_coverage_from_uv};

    #[test]
    fn face_chart_uvs_falls_back_for_degenerate_faces_inside_their_cell() {
        let points = [
            Vec3::ZERO,
            Vec3::new(1.0, 0.0, 0.0),
            Vec3::new(2.0, 0.0, 0.0),
        ];
        let uvs = face_chart_uvs(&points, 5, 7, 3, 64);
        assert_eq!(uvs.len(), 3);
        for uv in &uvs {
            assert!(uv[0] >= 5.0 / 64.0 && uv[0] <= 8.0 / 64.0, "{uv:?}");
            assert!(uv[1] >= 7.0 / 64.0 && uv[1] <= 10.0 / 64.0, "{uv:?}");
        }
        let layout = UvLayout {
            faces: vec![uvs],
            corner_verts: Vec::new(),
        };
        let coverage = rasterize_coverage_from_uv(&layout, 64).expect("fallback covers a texel");
        let covered: Vec<usize> = coverage
            .iter()
            .enumerate()
            .filter_map(|(index, value)| (*value != 0).then_some(index))
            .collect();
        assert!(!covered.is_empty());
        for index in covered {
            let x = index % 64;
            let y = index / 64;
            assert!(
                (5..8).contains(&x) && (7..10).contains(&y),
                "texel ({x},{y})"
            );
        }
    }
}
