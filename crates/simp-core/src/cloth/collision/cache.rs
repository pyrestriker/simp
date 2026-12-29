//! Per-substep cache of nearby object triangles for each cloth triangle.

use glam::Vec3;

use super::collider::Collider;

/// How far around a cloth triangle the candidate cache looks, as a multiple of
/// the contact thickness. This keeps half the contact gap as refresh margin;
/// a smaller reach misses contacts in the drape tests.
pub(in crate::cloth) const CACHE_REACH: f32 = 1.5;

/// Nearby object triangles for each cloth triangle, rebuilt for a substep and
/// refreshed when a solver correction moves a cloth triangle far enough that
/// an object just outside the old cache could come into contact.
///
/// The old query reaches `reach` from the old triangle bounds. If a triangle
/// moves by more than `reach - thickness`, an object outside that query can be
/// within `thickness` of the new position, so the cache must be rebuilt.
///
/// Instead of rebuilding every triangle box on each solver iteration, the
/// check compares each cloth vertex with its cached position. If a triangle
/// box grows past the margin on one axis, at least one of its vertices moved
/// past the margin on that axis, so the vertex check can never miss such a
/// move. It can refresh a little early when a vertex moves inside an unchanged
/// triangle box. A large move inside a face pass is caught at the next
/// iteration, before collision, so a new contact can wait one solver iteration.
#[derive(Default)]
pub(in crate::cloth) struct CandidateCache {
    offsets: Vec<usize>,
    list: Vec<usize>,
    positions: Vec<Vec3>,
    seen: Vec<u32>,
    stamp: u32,
}

impl CandidateCache {
    pub(in crate::cloth) fn rebuild(
        &mut self,
        collider: &Collider,
        positions: &[Vec3],
        tris: &[[usize; 3]],
        thickness: f32,
    ) {
        let count = collider.triangle_count();
        if self.seen.len() != count {
            self.seen.clear();
            self.seen.resize(count, 0);
            self.stamp = 0;
        }
        let reach = thickness * CACHE_REACH;
        self.offsets.clear();
        self.offsets.push(0);
        self.list.clear();
        for &[a, b, c] in tris {
            let lo = positions[a].min(positions[b]).min(positions[c]);
            let hi = positions[a].max(positions[b]).max(positions[c]);
            collider.collect_candidates(
                lo,
                hi,
                reach,
                &mut self.seen,
                &mut self.stamp,
                &mut self.list,
            );
            self.offsets.push(self.list.len());
        }
        self.positions.clear();
        self.positions.extend_from_slice(positions);
    }

    /// Rebuild the cache when a correction moves a cloth triangle far enough
    /// that an object outside the old cache could come into contact.
    pub(in crate::cloth) fn refresh_if_needed(
        &mut self,
        collider: &Collider,
        positions: &[Vec3],
        tris: &[[usize; 3]],
        thickness: f32,
    ) -> bool {
        if !collider.has_tris() {
            return false;
        }
        let margin = thickness * (CACHE_REACH - 1.0);
        if !self.moved(positions, margin) {
            return false;
        }
        self.rebuild(collider, positions, tris, thickness);
        true
    }

    fn moved(&self, positions: &[Vec3], margin: f32) -> bool {
        debug_assert_eq!(positions.len(), self.positions.len());
        positions
            .iter()
            .zip(&self.positions)
            .any(|(current, cached)| {
                (current.x - cached.x).abs() > margin
                    || (current.y - cached.y).abs() > margin
                    || (current.z - cached.z).abs() > margin
            })
    }

    pub(in crate::cloth) fn nearby(&self, triangle: usize) -> &[usize] {
        &self.list[self.offsets[triangle]..self.offsets[triangle + 1]]
    }
}
