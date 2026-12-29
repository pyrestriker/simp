//! Spatial grid and collision queries for fixed object triangles.

use glam::Vec3;

use super::contact::{TriContact, closest_on_triangle, triangle_contact};

/// Largest object that gets the convex-shape check in `Collider::new`.
const MAX_CONVEX_TRIS: usize = 1024;
/// Distance tolerance for the convex-shape check, in metres.
const CONVEX_TOLERANCE: f32 = 1e-5;

pub(in crate::cloth) struct Collider {
    tris: Vec<[Vec3; 3]>,
    normals: Vec<Vec3>,
    bounds: Option<(Vec3, Vec3)>,
    tri_bounds: Vec<(Vec3, Vec3)>,
    base: [i32; 3],
    dims: [usize; 3],
    cell: f32,
    grid: Vec<Vec<usize>>,
    /// True when the object triangles form one convex shape.
    convex: bool,
}

/// True when `point` lies inside `lo..=hi` on every axis.
pub(super) fn inside(point: Vec3, lo: Vec3, hi: Vec3) -> bool {
    point.x >= lo.x
        && point.y >= lo.y
        && point.z >= lo.z
        && point.x <= hi.x
        && point.y <= hi.y
        && point.z <= hi.z
}

/// True when two axis-aligned boxes overlap or touch.
pub(super) fn overlap(lo0: Vec3, hi0: Vec3, lo1: Vec3, hi1: Vec3) -> bool {
    lo0.x <= hi1.x
        && lo0.y <= hi1.y
        && lo0.z <= hi1.z
        && hi0.x >= lo1.x
        && hi0.y >= lo1.y
        && hi0.z >= lo1.z
}

/// Squared distance from `point` to the box `lo..=hi`.
pub(super) fn box_distance2(point: Vec3, lo: Vec3, hi: Vec3) -> f32 {
    let off = (lo - point).max(point - hi).max(Vec3::ZERO);
    off.length_squared()
}

/// Squared gap between two axis-aligned boxes; zero when they overlap.
pub(super) fn box_gap2(lo0: Vec3, hi0: Vec3, lo1: Vec3, hi1: Vec3) -> f32 {
    let off = (lo0 - hi1).max(lo1 - hi0).max(Vec3::ZERO);
    off.length_squared()
}

/// Grid cell that holds `point`, relative to `base`.
fn cell_index(point: Vec3, cell: f32, base: [i32; 3]) -> [i32; 3] {
    [
        (point.x / cell).floor() as i32 - base[0],
        (point.y / cell).floor() as i32 - base[1],
        (point.z / cell).floor() as i32 - base[2],
    ]
}

/// Grid cell that holds `point`, clamped to the grid.
fn clamped_cell(point: Vec3, cell: f32, base: [i32; 3], dims: [usize; 3]) -> [usize; 3] {
    let index = cell_index(point, cell, base);
    [
        index[0].clamp(0, dims[0] as i32 - 1) as usize,
        index[1].clamp(0, dims[1] as i32 - 1) as usize,
        index[2].clamp(0, dims[2] as i32 - 1) as usize,
    ]
}

/// Smallest and largest corner of a triangle.
fn tri_bounds(tri: &[Vec3; 3]) -> (Vec3, Vec3) {
    let lo = tri[0].min(tri[1]).min(tri[2]);
    let hi = tri[0].max(tri[1]).max(tri[2]);
    (lo, hi)
}

/// True when every face plane has all triangle corners behind it.
///
/// Objects over `MAX_CONVEX_TRIS` triangles skip the check so setup cost
/// stays bounded.
fn convex_shape(tris: &[[Vec3; 3]], normals: &[Vec3]) -> bool {
    if tris.len() > MAX_CONVEX_TRIS {
        return false;
    }
    tris.iter().zip(normals).all(|(tri, &normal)| {
        let offset = tri[0].dot(normal);
        tris.iter()
            .flatten()
            .all(|corner| corner.dot(normal) - offset <= CONVEX_TOLERANCE)
    })
}

impl Collider {
    pub(in crate::cloth) fn new(tris: Vec<[Vec3; 3]>, normals: Vec<Vec3>, thickness: f32) -> Self {
        let count = tris.len();
        let mut collider = Self {
            tris,
            normals,
            bounds: None,
            tri_bounds: Vec::with_capacity(count),
            base: [0; 3],
            dims: [0; 3],
            cell: 0.1,
            grid: Vec::new(),
            convex: false,
        };
        if count == 0 {
            return collider;
        }
        collider.convex = convex_shape(&collider.tris, &collider.normals);
        let mut min = collider.tris[0][0];
        let mut max = collider.tris[0][0];
        for tri in &collider.tris {
            for v in tri {
                min = min.min(*v);
                max = max.max(*v);
            }
        }
        let diag = (max - min).length().max(1e-3);
        let near = min - Vec3::splat(thickness);
        let far = max + Vec3::splat(thickness);
        let cell = (diag / 18.0).max(0.04);
        let base = cell_index(near, cell, [0; 3]);
        let dims = cell_index(far, cell, base).map(|axis| (axis + 1) as usize);
        collider.cell = cell;
        collider.base = base;
        collider.dims = dims;
        collider.bounds = Some((near, far));
        collider.grid = vec![Vec::new(); dims[0] * dims[1] * dims[2]];
        for (index, tri) in collider.tris.iter().enumerate() {
            let (lo, hi) = tri_bounds(tri);
            collider.tri_bounds.push((lo, hi));
            let [x0, y0, z0] = clamped_cell(lo - Vec3::splat(thickness), cell, base, dims);
            let [x1, y1, z1] = clamped_cell(hi + Vec3::splat(thickness), cell, base, dims);
            for x in x0..=x1 {
                for y in y0..=y1 {
                    for z in z0..=z1 {
                        let at = x + dims[0] * (y + dims[1] * z);
                        collider.grid[at].push(index);
                    }
                }
            }
        }
        collider
    }

    fn cell_at(&self, cell: [usize; 3]) -> &[usize] {
        let at = cell[0] + self.dims[0] * (cell[1] + self.dims[1] * cell[2]);
        &self.grid[at]
    }

    pub(in crate::cloth) fn has_tris(&self) -> bool {
        !self.tris.is_empty()
    }

    pub(in crate::cloth) fn triangle_count(&self) -> usize {
        self.tris.len()
    }

    pub(in crate::cloth) fn tris(&self) -> &[[Vec3; 3]] {
        &self.tris
    }

    pub(in crate::cloth) fn normals(&self) -> &[Vec3] {
        &self.normals
    }

    pub(in crate::cloth) fn bounds(&self) -> Option<(Vec3, Vec3)> {
        self.bounds
    }

    pub(in crate::cloth) fn tri_bounds(&self) -> &[(Vec3, Vec3)] {
        &self.tri_bounds
    }

    pub(in crate::cloth) fn cell_size(&self) -> f32 {
        self.cell
    }

    pub(in crate::cloth) fn grid_base(&self) -> [i32; 3] {
        self.base
    }

    pub(in crate::cloth) fn grid_dims(&self) -> [usize; 3] {
        self.dims
    }

    pub(in crate::cloth) fn grid_cells(&self) -> &[Vec<usize>] {
        &self.grid
    }

    /// Push `point` out of the nearest nearby triangle. Returns the contact
    /// normal. Using one triangle, not every nearby one in turn, keeps a point
    /// near a shared edge from bouncing between two faces.
    pub(in crate::cloth) fn push_out(&self, point: &mut Vec3, thickness: f32) -> Option<Vec3> {
        let (min_bound, max_bound) = self.bounds?;
        if !inside(*point, min_bound, max_bound) {
            return None;
        }
        // The bounds check above keeps the point in the grid, so its cell is
        // in range.
        let cell = cell_index(*point, self.cell, self.base);
        let list = self.cell_at([cell[0] as usize, cell[1] as usize, cell[2] as usize]);
        if list.is_empty() {
            return None;
        }
        let limit2 = thickness * thickness;
        let mut best: Option<(f32, Vec3, Vec3)> = None;
        for &index in list {
            let (tri_lo, tri_hi) = self.tri_bounds[index];
            if box_distance2(*point, tri_lo, tri_hi) >= limit2 {
                continue;
            }
            let tri = self.tris[index];
            let closest = closest_on_triangle(*point, tri[0], tri[1], tri[2]);
            let off = *point - closest;
            let d2 = off.length_squared();
            if d2 < limit2 && best.is_none_or(|(best_d2, _, _)| d2 < best_d2) {
                best = Some((d2, closest, self.normals[index]));
            }
        }
        let (d2, closest, normal) = best?;
        let off = *point - closest;
        let direction = if d2 > 1e-12 && off.dot(normal) >= 0.0 {
            off.normalize()
        } else {
            normal
        };
        *point = closest + direction * thickness;
        Some(direction)
    }

    /// Push a point that is deep inside a closed object to the nearest surface.
    ///
    /// The normal test is the sign of the nearest triangle: a point on the back
    /// side of its nearest face is inside a locally convex solid. This is used
    /// once before the solver starts, so a cloth shell that begins inside an
    /// object cannot stay buried. Shallow contacts stay in `push_out`.
    pub(in crate::cloth) fn recover_deep(&self, point: &mut Vec3, thickness: f32) -> Option<Vec3> {
        let (min_bound, max_bound) = self.bounds?;
        if !inside(*point, min_bound, max_bound) {
            return None;
        }
        let (d2, index, closest) = self.nearest_triangle(*point)?;
        let normal = self.normals[index];
        if d2 <= thickness * thickness {
            return None;
        }
        let off = *point - closest;
        if off.dot(normal) >= 0.0 {
            return None;
        }
        *point = closest + normal * thickness;
        Some(normal)
    }

    /// Add every object triangle within `reach` of the `cloth_lo..cloth_hi`
    /// box. Hash cells find the shortlist; the box test removes neighbours that
    /// only share a cell.
    pub(in crate::cloth) fn collect_candidates(
        &self,
        cloth_lo: Vec3,
        cloth_hi: Vec3,
        reach: f32,
        seen: &mut [u32],
        stamp: &mut u32,
        out: &mut Vec<usize>,
    ) {
        let Some((min_bound, max_bound)) = self.bounds else {
            return;
        };
        let expand = Vec3::splat(reach);
        let query_lo = cloth_lo - expand;
        let query_hi = cloth_hi + expand;
        if !overlap(query_lo, query_hi, min_bound, max_bound) {
            return;
        }
        let lo = query_lo.max(min_bound);
        let hi = query_hi.min(max_bound);
        *stamp = stamp.wrapping_add(1);
        if *stamp == 0 {
            seen.fill(0);
            *stamp = 1;
        }
        let stamp = *stamp;
        let [x0, y0, z0] = clamped_cell(lo, self.cell, self.base, self.dims);
        let [x1, y1, z1] = clamped_cell(hi, self.cell, self.base, self.dims);
        let dims = self.dims;
        for x in x0..=x1 {
            for y in y0..=y1 {
                for z in z0..=z1 {
                    let at = x + dims[0] * (y + dims[1] * z);
                    for &index in &self.grid[at] {
                        if seen[index] != stamp {
                            seen[index] = stamp;
                            let (tri_lo, tri_hi) = self.tri_bounds[index];
                            if overlap(query_lo, query_hi, tri_lo, tri_hi) {
                                out.push(index);
                            }
                        }
                    }
                }
            }
        }
    }

    /// Push a whole cloth triangle clear of nearby object triangles.
    ///
    /// The test covers cloth vertices, edges and faces against object vertices,
    /// edges and faces. It returns one contact normal for each cloth corner that
    /// moved, so the caller can mark contacts and apply friction.
    pub(in crate::cloth) fn push_triangle_out(
        &self,
        cloth: &mut [Vec3; 3],
        thickness: f32,
        candidates: &[usize],
    ) -> [Option<Vec3>; 3] {
        let mut applied = [None; 3];
        let Some((min_bound, max_bound)) = self.bounds else {
            return applied;
        };
        let cloth_lo = cloth[0].min(cloth[1]).min(cloth[2]);
        let cloth_hi = cloth[0].max(cloth[1]).max(cloth[2]);
        let lo = cloth_lo - Vec3::splat(thickness);
        let hi = cloth_hi + Vec3::splat(thickness);
        if !overlap(lo, hi, min_bound, max_bound) {
            return applied;
        }
        // Unit cloth normal for the reverse plane test. A degenerate cloth
        // triangle gives a zero normal, which disables that test.
        let cloth_normal = (cloth[1] - cloth[0])
            .cross(cloth[2] - cloth[0])
            .normalize_or_zero();
        let centroid = (cloth[0] + cloth[1] + cloth[2]) / 3.0;
        let mut centroid_in_front = false;
        let mut best: Option<TriContact> = None;
        for &index in candidates {
            let (tri_lo, tri_hi) = self.tri_bounds[index];
            if !overlap(lo, hi, tri_lo, tri_hi) {
                continue;
            }
            // Track whether an overlapping face plane is in front of the
            // centroid, for the recovery checks below.
            if !centroid_in_front && (centroid - self.tris[index][0]).dot(self.normals[index]) > 0.0
            {
                centroid_in_front = true;
            }
            let tri = self.tris[index];
            let Some(contact) = triangle_contact(
                cloth,
                &tri,
                self.normals[index],
                cloth_normal,
                thickness,
                cloth_lo,
                cloth_hi,
            ) else {
                continue;
            };
            if best.is_none_or(|best| contact.score > best.score) {
                best = Some(contact);
            }
        }
        let contact = match best {
            Some(contact) => contact,
            None => {
                match self.recover_triangle(cloth, thickness, lo, hi, candidates, centroid_in_front)
                {
                    Some(contact) => contact,
                    None => return applied,
                }
            }
        };
        for k in 0..3 {
            if contact.affected[k] {
                cloth[k] += contact.correction;
                applied[k] = Some(contact.normal);
            }
        }
        applied
    }

    /// Recover a cloth triangle that lies buried in an object.
    ///
    /// This runs only when no shallow contact was found. A face can recover
    /// the triangle only when every corner lies behind its plane by more than
    /// `thickness`. A convex object uses the nearest such face when the
    /// centroid is inside it. Any other object tries its overlapping candidate
    /// faces first, then every face unless the centroid is in front of an
    /// overlapping face plane.
    fn recover_triangle(
        &self,
        cloth: &[Vec3; 3],
        thickness: f32,
        lo: Vec3,
        hi: Vec3,
        candidates: &[usize],
        centroid_in_front: bool,
    ) -> Option<TriContact> {
        let (min_bound, max_bound) = self.bounds?;
        let centroid = (cloth[0] + cloth[1] + cloth[2]) / 3.0;
        if !inside(centroid, min_bound, max_bound) {
            return None;
        }
        let index = if self.convex {
            if centroid_in_front || !self.in_convex(centroid) {
                return None;
            }
            self.nearest_behind(cloth, centroid, thickness, 0..self.tris.len())?
        } else {
            let overlapping = candidates.iter().copied().filter(|&index| {
                let (tri_lo, tri_hi) = self.tri_bounds[index];
                overlap(lo, hi, tri_lo, tri_hi)
            });
            if let Some(index) = self.nearest_behind(cloth, centroid, thickness, overlapping) {
                index
            } else if centroid_in_front {
                return None;
            } else {
                self.nearest_behind(cloth, centroid, thickness, 0..self.tris.len())?
            }
        };
        // nearest_behind guarantees that every corner is more than
        // `thickness` behind the face plane.
        let normal = self.normals[index];
        let origin = self.tris[index][0];
        let distances = cloth.map(|corner| (corner - origin).dot(normal));
        let min_d = distances[0].min(distances[1]).min(distances[2]);
        Some(TriContact {
            correction: normal * (thickness - min_d),
            normal,
            affected: [true; 3],
            score: min_d,
        })
    }

    /// The face nearest `centroid` whose plane has all cloth corners more than
    /// `thickness` behind it, among `indices`.
    fn nearest_behind(
        &self,
        cloth: &[Vec3; 3],
        centroid: Vec3,
        thickness: f32,
        indices: impl Iterator<Item = usize>,
    ) -> Option<usize> {
        self.nearest_face(centroid, indices, |index| {
            self.behind_plane(cloth, index, thickness)
        })
        .map(|(_, index, _)| index)
    }

    /// True when `point` is behind every face plane of a convex collider.
    fn in_convex(&self, point: Vec3) -> bool {
        self.tris
            .iter()
            .zip(&self.normals)
            .all(|(tri, &normal)| (point - tri[0]).dot(normal) <= 0.0)
    }

    /// True when every corner of `cloth` is more than `thickness` behind the
    /// plane of object triangle `index`.
    fn behind_plane(&self, cloth: &[Vec3; 3], index: usize, thickness: f32) -> bool {
        let tri = &self.tris[index];
        let normal = self.normals[index];
        cloth
            .iter()
            .all(|corner| (*corner - tri[0]).dot(normal) < -thickness)
    }

    /// The object triangle closest to `point`: squared distance, index and the
    /// closest point on that triangle.
    fn nearest_triangle(&self, point: Vec3) -> Option<(f32, usize, Vec3)> {
        self.nearest_face(point, 0..self.tris.len(), |_| true)
    }

    /// The accepted triangle nearest `point`, with box pruning: squared
    /// distance, index and closest point.
    fn nearest_face(
        &self,
        point: Vec3,
        indices: impl Iterator<Item = usize>,
        accept: impl Fn(usize) -> bool,
    ) -> Option<(f32, usize, Vec3)> {
        let mut best: Option<(f32, usize, Vec3)> = None;
        for index in indices {
            let (tri_lo, tri_hi) = self.tri_bounds[index];
            if let Some((best_d2, _, _)) = best
                && box_distance2(point, tri_lo, tri_hi) >= best_d2
            {
                continue;
            }
            if !accept(index) {
                continue;
            }
            let tri = self.tris[index];
            let closest = closest_on_triangle(point, tri[0], tri[1], tri[2]);
            let d2 = (point - closest).length_squared();
            if best.is_none_or(|(best_d2, _, _)| d2 < best_d2) {
                best = Some((d2, index, closest));
            }
        }
        best
    }
}
