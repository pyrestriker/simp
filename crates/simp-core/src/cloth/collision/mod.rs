//! Cloth collision detection: spatial grid, candidate cache and contacts.

mod cache;
mod collider;
mod contact;

#[cfg(test)]
pub(super) use cache::CACHE_REACH;
pub(super) use cache::CandidateCache;
pub(super) use collider::Collider;
