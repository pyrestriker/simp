//! Flat triangle list for the renderer.

use glam::Vec3;

/// An indexed triangle mesh with one normal per vertex, ready for upload.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TriMesh {
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    /// Optional UV per vertex; empty when the mesh has no paint UVs.
    pub uvs: Vec<[f32; 2]>,
    pub indices: Vec<u32>,
}

impl TriMesh {
    pub fn triangle_count(&self) -> usize {
        self.indices.len() / 3
    }

    pub fn is_empty(&self) -> bool {
        self.indices.is_empty()
    }

    /// True when every position, normal and UV is finite.
    pub fn is_finite(&self) -> bool {
        self.positions
            .iter()
            .all(|p| p.iter().all(|v| v.is_finite()))
            && self.normals.iter().all(|n| n.iter().all(|v| v.is_finite()))
            && self.uvs.iter().all(|uv| uv.iter().all(|v| v.is_finite()))
    }

    /// Axis-aligned bounds as `(min, max)`, or `None` for an empty mesh.
    pub fn bounds(&self) -> Option<(Vec3, Vec3)> {
        let mut iter = self.positions.iter().map(|p| Vec3::from_array(*p));
        let first = iter.next()?;
        let (mut min, mut max) = (first, first);
        for p in iter {
            min = min.min(p);
            max = max.max(p);
        }
        Some((min, max))
    }
}

/// Grid line segments on the XZ plane, as pairs of points, one line per step.
pub fn grid_lines(half: f32, step: f32) -> Vec<[f32; 3]> {
    let mut points = Vec::new();
    let count = (half / step).floor() as i32;
    for i in -count..=count {
        let t = i as f32 * step;
        // Line parallel to Z, then parallel to X.
        points.extend_from_slice(&[[t, 0.0, -half], [t, 0.0, half]]);
        points.extend_from_slice(&[[-half, 0.0, t], [half, 0.0, t]]);
    }
    points
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grid_lines_are_point_pairs() {
        // 9 offsets across the grid, two lines each, two points per line.
        let grid = grid_lines(1.0, 0.25);
        assert_eq!(grid.len(), 9 * 2 * 2);
        assert!(grid.iter().all(|p| p[1] == 0.0), "the grid lies on Y = 0");
    }
}
