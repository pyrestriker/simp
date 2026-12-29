use glam::{Mat4, Vec3};

use super::*;
use crate::mesh::Mesh;

fn assert_close(a: f32, b: f32) {
    assert!((a - b).abs() < 1e-4, "{a} != {b}");
}

fn assert_matrix_close(a: Mat4, b: Mat4) {
    for (x, y) in a.to_cols_array().into_iter().zip(b.to_cols_array()) {
        assert!((x - y).abs() < 1e-4, "{a:?} != {b:?}");
    }
}

fn sample_rig(vertex_count: usize) -> Rig {
    let mut rig = Rig::new(vertex_count);
    let hips = rig.add_bone(HIPS, None, Vec3::ZERO, Vec3::Y).expect("hips");
    let spine = rig
        .add_bone(SPINE, Some(hips), Vec3::Y, Vec3::Y * 2.0)
        .expect("spine");
    let chest = rig
        .add_bone(CHEST, Some(spine), Vec3::Y * 2.0, Vec3::Y * 3.0)
        .expect("chest");
    rig.add_bone(
        UPPER_ARM_L,
        Some(chest),
        Vec3::new(0.2, 2.8, 0.0),
        Vec3::new(0.7, 2.8, 0.0),
    )
    .expect("arm");
    rig
}

#[test]
fn main_bone_names_are_unique_and_cover_the_main_set() {
    assert_eq!(MAIN_BONES.len(), 17);
    let mut names: Vec<&str> = MAIN_BONES.to_vec();
    names.sort_unstable();
    names.dedup();
    assert_eq!(names.len(), MAIN_BONES.len(), "main bone names are unique");
    for name in [
        HIPS,
        SPINE,
        CHEST,
        NECK,
        HEAD,
        UPPER_ARM_L,
        FOREARM_L,
        HAND_L,
        UPPER_ARM_R,
        FOREARM_R,
        HAND_R,
        THIGH_L,
        SHIN_L,
        FOOT_L,
        THIGH_R,
        SHIN_R,
        FOOT_R,
    ] {
        assert!(MAIN_BONES.contains(&name), "missing main bone {name}");
    }
}

#[test]
fn skeleton_builds_a_tree_with_queries_and_edits() {
    let mut skeleton = Skeleton::new();
    assert!(skeleton.is_empty());
    assert_eq!(skeleton.root(), None);
    let hips = skeleton
        .add_bone(HIPS, None, Vec3::ZERO, Vec3::Y)
        .expect("hips");
    let spine = skeleton
        .add_bone(SPINE, Some(hips), Vec3::Y, Vec3::Y * 2.0)
        .expect("spine");
    let chest = skeleton
        .add_bone(CHEST, Some(spine), Vec3::Y * 2.0, Vec3::Y * 3.0)
        .expect("chest");
    let arm = skeleton
        .add_bone(
            UPPER_ARM_L,
            Some(chest),
            Vec3::new(0.2, 2.8, 0.0),
            Vec3::new(0.7, 2.8, 0.0),
        )
        .expect("arm");
    assert_eq!((hips, spine, chest, arm), (0, 1, 2, 3));
    assert_eq!(skeleton.bone_count(), 4);
    assert_eq!(skeleton.root(), Some(hips));
    assert_eq!(skeleton.find(HIPS), Some(hips));
    assert_eq!(skeleton.find("missing"), None);
    assert_eq!(skeleton.bone(arm).name(), UPPER_ARM_L);
    assert_eq!(skeleton.bone(arm).parent(), Some(chest));
    assert_eq!(skeleton.bone(arm).head(), Vec3::new(0.2, 2.8, 0.0));
    assert_eq!(skeleton.bone(arm).tail(), Vec3::new(0.7, 2.8, 0.0));
    assert_close(skeleton.bone(arm).length(), 0.5);
    assert!(skeleton.bone(arm).direction().distance(Vec3::X) < 1e-6);
    assert_eq!(
        skeleton.children(chest).collect::<Vec<_>>(),
        vec![arm],
        "children are listed in index order"
    );
    assert!(skeleton.children(arm).next().is_none());
    assert!(skeleton.is_ancestor(hips, arm));
    assert!(skeleton.is_ancestor(chest, arm));
    assert!(!skeleton.is_ancestor(arm, hips));
    assert!(!skeleton.is_ancestor(arm, arm));
    assert!(!skeleton.is_ancestor(arm, 99));
    skeleton.validate().expect("valid tree");

    skeleton
        .set_bone_rest(arm, Vec3::new(0.2, 2.9, 0.0), Vec3::new(0.8, 2.9, 0.0))
        .expect("move bone");
    assert_close(skeleton.bone(arm).length(), 0.6);
    skeleton.set_parent(arm, Some(spine)).expect("reparent");
    assert_eq!(skeleton.bone(arm).parent(), Some(spine));
    assert_eq!(skeleton.children(chest).count(), 0);
    assert_eq!(
        skeleton.children(spine).collect::<Vec<_>>(),
        vec![chest, arm]
    );
}

#[test]
fn skeleton_rejects_bad_bones_and_bad_parents() {
    let mut skeleton = Skeleton::new();
    assert_eq!(
        skeleton.add_bone("", None, Vec3::ZERO, Vec3::Y),
        Err(SkeletonError::EmptyBoneName)
    );
    assert_eq!(
        skeleton.add_bone("  ", None, Vec3::ZERO, Vec3::Y),
        Err(SkeletonError::EmptyBoneName)
    );
    assert_eq!(
        skeleton.add_bone("bad", None, Vec3::ZERO, Vec3::ZERO),
        Err(SkeletonError::ZeroLengthBone { bone: 0 })
    );
    assert_eq!(
        skeleton.add_bone("bad", None, Vec3::NAN, Vec3::Y),
        Err(SkeletonError::NonFiniteBone { bone: 0 })
    );
    assert_eq!(
        skeleton.add_bone("bad", None, Vec3::splat(3e38), Vec3::splat(-3e38)),
        Err(SkeletonError::NonFiniteBone { bone: 0 })
    );
    assert!(skeleton.is_empty());
    let hips = skeleton
        .add_bone(HIPS, None, Vec3::ZERO, Vec3::Y)
        .expect("hips");
    assert_eq!(
        skeleton.add_bone(HIPS, Some(hips), Vec3::ZERO, Vec3::Y),
        Err(SkeletonError::DuplicateBoneName(HIPS.to_string()))
    );
    assert_eq!(
        skeleton.add_bone("spine", None, Vec3::ZERO, Vec3::Y),
        Err(SkeletonError::MultipleRoots { count: 2 })
    );
    assert_eq!(
        skeleton.add_bone("spine", Some(9), Vec3::ZERO, Vec3::Y),
        Err(SkeletonError::UnknownParent { bone: 1, parent: 9 })
    );
    let spine = skeleton
        .add_bone(SPINE, Some(hips), Vec3::Y, Vec3::Y * 2.0)
        .expect("spine");
    assert_eq!(
        skeleton.set_bone_rest(9, Vec3::ZERO, Vec3::Y),
        Err(SkeletonError::UnknownBone { bone: 9 })
    );
    assert_eq!(
        skeleton.set_bone_rest(hips, Vec3::ZERO, Vec3::ZERO),
        Err(SkeletonError::ZeroLengthBone { bone: hips })
    );
    assert_eq!(
        skeleton.set_parent(9, Some(hips)),
        Err(SkeletonError::UnknownBone { bone: 9 })
    );
    assert_eq!(
        skeleton.set_parent(spine, Some(9)),
        Err(SkeletonError::UnknownParent {
            bone: spine,
            parent: 9
        })
    );
    assert_eq!(
        skeleton.set_parent(spine, Some(spine)),
        Err(SkeletonError::ParentCycle {
            bone: spine,
            parent: spine
        })
    );
    assert_eq!(
        skeleton.set_parent(hips, Some(spine)),
        Err(SkeletonError::ParentCycle {
            bone: hips,
            parent: spine
        })
    );
    assert_eq!(
        skeleton.set_parent(spine, None),
        Err(SkeletonError::MultipleRoots { count: 2 })
    );
    skeleton.set_parent(hips, None).expect("root stays root");
    skeleton.validate().expect("tree unchanged after errors");
}

#[test]
fn skeleton_refuses_more_than_the_bone_limit() {
    let mut skeleton = Skeleton::new();
    let mut parent = None;
    for index in 0..MAX_BONES {
        let head = Vec3::new(index as f32, 0.0, 0.0);
        let tail = head + Vec3::Y;
        parent = Some(
            skeleton
                .add_bone(&format!("b{index}"), parent, head, tail)
                .expect("bone"),
        );
    }
    assert_eq!(skeleton.bone_count(), MAX_BONES);
    let head = Vec3::new(MAX_BONES as f32, 0.0, 0.0);
    assert_eq!(
        skeleton.add_bone("extra", parent, head, head + Vec3::Y),
        Err(SkeletonError::TooManyBones {
            count: MAX_BONES + 1
        })
    );
}

#[test]
fn rest_transforms_follow_parents_and_bind_to_rest() {
    let mut skeleton = Skeleton::new();
    let hips = skeleton
        .add_bone(HIPS, None, Vec3::ZERO, Vec3::Y)
        .expect("hips");
    let spine = skeleton
        .add_bone(SPINE, Some(hips), Vec3::Y, Vec3::Y * 2.0)
        .expect("spine");
    let arm = skeleton
        .add_bone(
            UPPER_ARM_L,
            Some(spine),
            Vec3::new(0.2, 1.8, 0.0),
            Vec3::new(0.7, 1.8, 0.0),
        )
        .expect("arm");
    let leg = skeleton
        .add_bone(
            THIGH_R,
            Some(hips),
            Vec3::new(-0.1, 0.0, 0.0),
            Vec3::new(-0.1, -0.8, 0.0),
        )
        .expect("leg");

    assert_matrix_close(
        skeleton.rest_world(hips),
        Mat4::from_rotation_translation(glam::Quat::IDENTITY, Vec3::ZERO),
    );
    for index in [hips, spine, arm, leg] {
        let bone = skeleton.bone(index);
        let world = skeleton.rest_world(index);
        let origin = world.transform_point3(Vec3::ZERO);
        assert!(origin.distance(bone.head()) < 1e-5);
        let direction = world.transform_vector3(Vec3::Y);
        assert!(direction.distance(bone.direction()) < 1e-5);
        let local = skeleton.rest_local(index);
        let expected = match bone.parent() {
            Some(parent) => skeleton.rest_world(parent) * local,
            None => local,
        };
        assert_matrix_close(expected, world);
        let bind = skeleton.inverse_bind_matrices()[index];
        assert_matrix_close(bind * world, Mat4::IDENTITY);
    }
    assert_eq!(skeleton.rest_world_matrices().len(), 4);
    assert_eq!(skeleton.inverse_bind_matrices().len(), 4);
    assert_matrix_close(skeleton.rest_local(spine), Mat4::from_translation(Vec3::Y));
    let arm_local = skeleton.rest_local(arm);
    assert!(
        arm_local
            .transform_point3(Vec3::ZERO)
            .distance(Vec3::new(0.2, 0.8, 0.0))
            < 1e-5
    );
}

#[test]
fn set_weights_normalizes_limits_and_orders_influences() {
    let mut weights = SkinWeights::new(2, 3);
    assert_eq!(weights.vertex_count(), 2);
    assert_eq!(weights.bone_count(), 3);
    assert!(weights.weights(0).is_empty());
    weights
        .set_weights(
            0,
            &[
                Influence::new(0, 2.0),
                Influence::new(1, 1.0),
                Influence::new(2, 1.0),
            ],
        )
        .expect("normalize");
    let stored = weights.weights(0);
    assert_eq!(stored.len(), 3);
    assert_eq!(stored[0], Influence::new(0, 0.5));
    assert_eq!(stored[1], Influence::new(1, 0.25));
    assert_eq!(stored[2], Influence::new(2, 0.25));
    assert_close(weights.weight_for(0, 0), 0.5);
    assert_close(weights.weight_for(0, 2), 0.25);
    assert_eq!(weights.weight_for(0, 9), 0.0);
    assert_eq!(weights.weight_for(1, 0), 0.0);
    let sum: f32 = stored.iter().map(|influence| influence.weight).sum();
    assert_close(sum, 1.0);
    weights
        .set_weights(
            1,
            &[
                Influence::new(1, 0.0),
                Influence::new(2, 3.0),
                Influence::new(0, 3.0),
            ],
        )
        .expect("zero weight is ignored");
    assert_eq!(
        weights.weights(1),
        &[Influence::new(0, 0.5), Influence::new(2, 0.5)],
        "equal weights sort by bone index and zero entries are dropped"
    );
    weights.validate().expect("normalized weights");

    // Tiny positive weights must not overflow the reciprocal during
    // normalization.
    let tiny = f32::from_bits(1);
    weights
        .set_weights(0, &[Influence::new(0, tiny), Influence::new(1, tiny * 3.0)])
        .expect("subnormal weights normalize");
    assert_eq!(
        weights.weights(0),
        &[Influence::new(1, 0.75), Influence::new(0, 0.25)]
    );
    assert!(
        weights
            .weights(0)
            .iter()
            .all(|influence| influence.weight.is_finite())
    );
    weights.validate().expect("subnormal weights stay valid");
}

#[test]
#[should_panic]
fn out_of_range_weight_lookup_panics() {
    let weights = SkinWeights::new(1, 1);
    let _ = weights.weights(99);
}

#[test]
fn set_weights_rejects_bad_influences_without_changing_weights() {
    let mut weights = SkinWeights::new(1, 5);
    weights
        .set_weights(0, &[Influence::new(0, 1.0)])
        .expect("initial weight");
    let too_many = [
        Influence::new(0, 0.2),
        Influence::new(1, 0.2),
        Influence::new(2, 0.2),
        Influence::new(3, 0.2),
        Influence::new(4, 0.2),
    ];
    assert_eq!(
        weights.set_weights(0, &too_many),
        Err(WeightError::TooManyInfluences {
            vertex: 0,
            count: 5
        })
    );
    assert_eq!(
        weights.set_weights(0, &[Influence::new(5, 1.0)]),
        Err(WeightError::UnknownBone { vertex: 0, bone: 5 })
    );
    assert_eq!(
        weights.set_weights(0, &[Influence::new(0, f32::INFINITY)]),
        Err(WeightError::NonFiniteWeight { vertex: 0 })
    );
    assert_eq!(
        weights.set_weights(0, &[Influence::new(0, -0.5)]),
        Err(WeightError::NegativeWeight { vertex: 0 })
    );
    assert_eq!(
        weights.set_weights(0, &[Influence::new(0, 0.5), Influence::new(0, 0.5)]),
        Err(WeightError::DuplicateBone { vertex: 0, bone: 0 })
    );
    assert_eq!(
        weights.set_weights(0, &[]),
        Err(WeightError::NoWeight { vertex: 0 })
    );
    assert_eq!(
        weights.set_weights(0, &[Influence::new(0, 0.0)]),
        Err(WeightError::NoWeight { vertex: 0 })
    );
    assert_eq!(
        weights.set_weights(2, &[Influence::new(0, 1.0)]),
        Err(WeightError::UnknownVertex {
            vertex: 2,
            count: 1
        })
    );
    assert_eq!(
        weights.weights(0),
        &[Influence::new(0, 1.0)],
        "failed calls keep the old weights"
    );
}

#[test]
fn set_bone_weight_paints_one_bone_and_keeps_the_vertex_normalized() {
    let mut weights = SkinWeights::new(1, 6);
    weights
        .set_weights(0, &[Influence::new(0, 1.0)])
        .expect("start");
    weights.set_bone_weight(0, 1, 0.25).expect("paint new bone");
    assert_eq!(
        weights.weights(0),
        &[Influence::new(0, 0.75), Influence::new(1, 0.25)]
    );
    weights.set_bone_weight(0, 0, 0.5).expect("paint existing");
    assert_eq!(
        weights.weights(0),
        &[Influence::new(0, 0.5), Influence::new(1, 0.5)]
    );
    weights
        .set_bone_weight(0, 2, 0.0)
        .expect("absent zero no-op");
    assert_eq!(weights.weights(0).len(), 2);
    weights.set_bone_weight(0, 0, 0.0).expect("remove bone");
    assert_eq!(weights.weights(0), &[Influence::new(1, 1.0)]);
    weights
        .set_bone_weight(0, 1, 0.3)
        .expect("last bone stays 1");
    assert_eq!(weights.weights(0), &[Influence::new(1, 1.0)]);
    weights.set_bone_weight(0, 2, 0.2).expect("add third");
    weights.set_bone_weight(0, 3, 0.2).expect("add fourth");
    weights.set_bone_weight(0, 4, 0.2).expect("add fourth");
    assert_eq!(weights.weights(0).len(), 4);
    assert_eq!(
        weights.set_bone_weight(0, 5, 0.2),
        Err(WeightError::TooManyInfluences {
            vertex: 0,
            count: 5
        })
    );
    weights
        .set_bone_weight(0, 5, 1.0)
        .expect("full weight replaces all other bones");
    assert_eq!(weights.weights(0), &[Influence::new(5, 1.0)]);
    assert_eq!(
        weights.set_bone_weight(0, 5, 0.0),
        Err(WeightError::NoWeight { vertex: 0 })
    );
    assert_eq!(
        weights.set_bone_weight(0, 5, 1.5),
        Err(WeightError::WeightOutOfRange {
            vertex: 0,
            weight: 1.5
        })
    );
    assert_eq!(
        weights.set_bone_weight(0, 5, f32::NAN),
        Err(WeightError::NonFiniteWeight { vertex: 0 })
    );
    assert_eq!(
        weights.set_bone_weight(0, 9, 0.5),
        Err(WeightError::UnknownBone { vertex: 0, bone: 9 })
    );
    assert_eq!(
        weights.set_bone_weight(3, 0, 0.5),
        Err(WeightError::UnknownVertex {
            vertex: 3,
            count: 1
        })
    );
    weights.validate().expect("painting keeps valid weights");
}

#[test]
fn set_bone_count_rejects_shrinking_used_bones() {
    let mut weights = SkinWeights::new(1, 2);
    weights
        .set_weights(0, &[Influence::new(0, 0.5), Influence::new(1, 0.5)])
        .expect("weights");
    assert_eq!(
        weights.set_bone_count(1),
        Err(WeightError::UnknownBone { vertex: 0, bone: 1 })
    );
    assert_eq!(weights.bone_count(), 2);
    weights.set_bone_count(3).expect("grow bone count");
    assert_eq!(weights.bone_count(), 3);
    weights.set_bone_count(2).expect("shrink unused bones");
    assert_eq!(weights.bone_count(), 2);
}

#[test]
fn push_vertex_and_extend_vertices_weighted_keep_old_weights() {
    let mut weights = SkinWeights::new(1, 2);
    weights
        .set_weights(0, &[Influence::new(1, 1.0)])
        .expect("old weight");
    assert_eq!(
        weights.push_vertex(&[Influence::new(5, 1.0)]),
        Err(WeightError::UnknownBone { vertex: 1, bone: 5 }),
        "a bad push does not grow the weight list"
    );
    assert_eq!(weights.vertex_count(), 1);
    assert_eq!(
        weights.push_vertex(&[Influence::new(0, 0.5), Influence::new(1, 0.5)]),
        Ok(1)
    );
    weights.validate().expect("pushed weights normalize");

    let mut rig = sample_rig(2);
    rig.set_weights(0, &[Influence::new(2, 1.0)])
        .expect("vertex 0");
    rig.set_weights(1, &[Influence::new(3, 1.0)])
        .expect("vertex 1");
    rig.extend_vertices_weighted(5, 0).expect("extend");
    assert_eq!(rig.weights().vertex_count(), 5);
    assert_eq!(rig.weights().weights(0), &[Influence::new(2, 1.0)]);
    assert_eq!(rig.weights().weights(1), &[Influence::new(3, 1.0)]);
    for vertex in 2..5 {
        assert_eq!(rig.weights().weights(vertex), &[Influence::new(0, 1.0)]);
    }
    rig.validate(5).expect("extended rig validates");
    rig.extend_vertices_weighted(3, 0).expect("no-op shrink");
    assert_eq!(rig.weights().vertex_count(), 5);
    assert!(rig.extend_vertices_weighted(6, 9).is_err());
    assert_eq!(rig.weights().vertex_count(), 5);
}

#[test]
fn validate_reports_unweighted_vertices() {
    let mut weights = SkinWeights::new(2, 1);
    assert_eq!(weights.validate(), Err(WeightError::NoWeight { vertex: 0 }));
    weights
        .set_weights(0, &[Influence::new(0, 1.0)])
        .expect("first vertex");
    assert_eq!(weights.validate(), Err(WeightError::NoWeight { vertex: 1 }));
    weights
        .set_weights(1, &[Influence::new(0, 1.0)])
        .expect("second vertex");
    weights.validate().expect("all vertices weighted");
}

#[test]
fn rig_keeps_bone_counts_in_step_and_validates_against_the_mesh() {
    let mut rig = sample_rig(2);
    assert_eq!(rig.skeleton().bone_count(), 4);
    assert_eq!(rig.weights().bone_count(), 4);
    assert_eq!(rig.weights().vertex_count(), 2);
    rig.set_weights(0, &[Influence::new(0, 1.0)])
        .expect("root weight");
    rig.set_weights(1, &[Influence::new(0, 0.5), Influence::new(3, 0.5)])
        .expect("arm weight");
    rig.validate(2).expect("valid rig");
    assert_eq!(
        rig.validate(3),
        Err(RigError::VertexCount {
            expected: 3,
            found: 2
        })
    );
    assert_eq!(
        rig.set_bone_weight(0, 99, 0.5),
        Err(RigError::Weights(WeightError::UnknownBone {
            vertex: 0,
            bone: 99
        }))
    );
    assert_eq!(
        rig.set_parent(0, Some(3)),
        Err(RigError::Skeleton(SkeletonError::ParentCycle {
            bone: 0,
            parent: 3
        }))
    );
    rig.set_bone_rest(3, Vec3::new(0.2, 2.9, 0.0), Vec3::new(0.8, 2.9, 0.0))
        .expect("move arm");
    assert_eq!(
        rig.add_bone("extra", None, Vec3::ZERO, Vec3::Y),
        Err(RigError::Skeleton(SkeletonError::MultipleRoots {
            count: 2
        }))
    );
    assert_eq!(rig.weights().bone_count(), 4, "failed add keeps counts");

    let rig = Rig::from_parts(rig.skeleton().clone(), rig.weights().clone()).expect("same count");
    assert_eq!(rig.skeleton().bone_count(), 4);

    let skeleton = Skeleton::new();
    let weights = SkinWeights::new(0, 1);
    assert_eq!(
        Rig::from_parts(skeleton, weights),
        Err(RigError::BoneCount {
            skeleton: 0,
            weights: 1
        })
    );
}

fn add_box(positions: &mut Vec<Vec3>, faces: &mut Vec<Vec<u32>>, min: Vec3, max: Vec3) {
    let base = positions.len() as u32;
    positions.extend([
        Vec3::new(min.x, min.y, max.z),
        Vec3::new(max.x, min.y, max.z),
        Vec3::new(max.x, max.y, max.z),
        Vec3::new(min.x, max.y, max.z),
        Vec3::new(min.x, min.y, min.z),
        Vec3::new(max.x, min.y, min.z),
        Vec3::new(max.x, max.y, min.z),
        Vec3::new(min.x, max.y, min.z),
    ]);
    for face in [
        [0u32, 1, 2, 3],
        [5, 4, 7, 6],
        [4, 0, 3, 7],
        [1, 5, 6, 2],
        [3, 2, 6, 7],
        [4, 5, 1, 0],
    ] {
        faces.push(face.iter().map(|index| base + index).collect());
    }
}

fn person_with_arms() -> Mesh {
    let mut positions = Vec::new();
    let mut faces = Vec::new();
    add_box(
        &mut positions,
        &mut faces,
        Vec3::new(-0.25, 0.0, -0.15),
        Vec3::new(0.25, 1.0, 0.15),
    );
    add_box(
        &mut positions,
        &mut faces,
        Vec3::new(0.25, 0.6, -0.05),
        Vec3::new(0.95, 0.75, 0.05),
    );
    add_box(
        &mut positions,
        &mut faces,
        Vec3::new(-0.95, 0.6, -0.05),
        Vec3::new(-0.25, 0.75, 0.05),
    );
    Mesh::from_polygons(positions, faces).expect("person mesh")
}

#[test]
fn auto_bone_finds_body_and_extends_to_arms() {
    let mesh = person_with_arms();
    let skeleton = auto_bone(&mesh).expect("auto bone");
    skeleton.validate().expect("valid skeleton");
    assert_eq!(skeleton.find(HIPS), Some(0));
    assert_eq!(skeleton.find(SPINE), Some(1));
    assert_eq!(skeleton.find(CHEST), Some(2));
    assert_eq!(skeleton.find(HEAD), Some(3));
    assert_eq!(skeleton.root(), Some(0));
    assert!(skeleton.bone_count() >= 8, "core and two arm chains");
    for index in 0..skeleton.bone_count() {
        if skeleton.bone(index).parent().is_some() {
            assert!(
                skeleton.is_connected(index),
                "bone {index} is joined to its parent's tail"
            );
        }
    }
    let left = skeleton.find(UPPER_ARM_L).expect("left arm");
    let left_forearm = skeleton.find(FOREARM_L).expect("left forearm");
    let right = skeleton.find(UPPER_ARM_R).expect("right arm");
    let right_forearm = skeleton.find(FOREARM_R).expect("right forearm");
    assert_eq!(skeleton.bone(left_forearm).parent(), Some(left));
    assert_eq!(skeleton.bone(right_forearm).parent(), Some(right));
    assert!(skeleton.bone(left_forearm).tail().x > 0.6);
    assert!(skeleton.bone(right_forearm).tail().x < -0.6);
    for bone in [left, right] {
        let parent = skeleton.bone(bone).parent().expect("arm parent");
        assert!((0..4).contains(&parent), "arm hangs off the core body");
    }
    let hips = skeleton.bone(0);
    assert!(hips.head().y < 0.2 && hips.tail().y <= 0.45);
    assert!((hips.head().x).abs() < 1e-4 && (hips.head().z).abs() < 1e-4);
}

#[test]
fn auto_bone_handles_basic_shapes_and_errors() {
    let cube = crate::primitives::cube(1.0);
    let skeleton = auto_bone(&cube).expect("cube skeleton");
    skeleton.validate().expect("valid");
    assert_eq!(skeleton.bone_count(), 4, "a cube is all body");
    assert_eq!(skeleton.find(HEAD), Some(3));

    let empty = Mesh::default();
    assert_eq!(auto_bone(&empty), Err(AutoBoneError::EmptyMesh));

    let flat = Mesh::from_polygons(
        vec![Vec3::ZERO, Vec3::ZERO, Vec3::ZERO],
        vec![vec![0, 1, 2]],
    );
    if let Ok(mesh) = flat {
        assert_eq!(auto_bone(&mesh), Err(AutoBoneError::Degenerate));
    }

    let bad = Mesh::from_polygons(vec![Vec3::NAN, Vec3::X, Vec3::Y], vec![vec![0, 1, 2]]);
    if let Ok(mesh) = bad {
        assert!(matches!(
            auto_bone(&mesh),
            Err(AutoBoneError::NonFinitePosition { vertex: 0 })
        ));
    }
}

#[test]
fn distance_weights_normalize_and_follow_nearest_bones() {
    let mesh = crate::primitives::cube(2.0);
    let mut skeleton = Skeleton::new();
    skeleton
        .add_bone(
            HIPS,
            None,
            Vec3::new(0.0, -1.0, 0.0),
            Vec3::new(0.0, 0.0, 0.0),
        )
        .unwrap();
    skeleton
        .add_bone(
            SPINE,
            Some(0),
            Vec3::new(0.0, 0.0, 0.0),
            Vec3::new(0.0, 1.0, 0.0),
        )
        .unwrap();
    let positions: Vec<Vec3> = mesh.positions().collect();
    let weights = distance_weights(&skeleton, positions.iter().copied(), 4.0).expect("weights");
    let rig = Rig::from_parts(skeleton, weights).expect("rig");
    rig.validate(positions.len()).expect("all weighted");
    for vertex in 0..positions.len() {
        let list = rig.weights().weights(vertex);
        assert!(!list.is_empty() && list.len() <= MAX_INFLUENCES);
        let sum: f32 = list.iter().map(|influence| influence.weight).sum();
        assert!((sum - 1.0).abs() < 1e-4);
    }
    // The top corners sit nearer the spine bone than the hips bone.
    let top = positions
        .iter()
        .position(|point| point.y > 0.5)
        .expect("top corner");
    assert!(
        rig.weights().weight_for(top, 1) > rig.weights().weight_for(top, 0),
        "spine wins near the top"
    );
    assert_eq!(
        distance_weights(&rig.skeleton().clone(), positions.iter().copied(), 0.5),
        Err(RigError::DistancePower { power: 0.5 })
    );
    assert_eq!(
        distance_weights(&Skeleton::new(), positions.iter().copied(), 2.0),
        Err(RigError::NoBones)
    );
    let mut rig = rig;
    let wrong = crate::primitives::plane(1.0, 2);
    assert!(matches!(
        rig.assign_distance_weights(&wrong, 2.0),
        Err(RigError::VertexCount { .. })
    ));
    rig.assign_distance_weights(&mesh, 2.0).expect("rebind");
    rig.validate(positions.len()).expect("still valid");
}

#[test]
fn auto_bone_binds_a_valid_rig_and_weight_paint_edits_it() {
    let mesh = crate::primitives::cube(2.0);
    let mut rig = Rig::auto_bone(&mesh).expect("auto rig");
    rig.validate(mesh.vert_count()).expect("bound rig");
    let positions: Vec<Vec3> = mesh.positions().collect();
    let bone_count = rig.skeleton().bone_count();
    let dab = WeightDab {
        center: Vec3::ZERO,
        radius: 1000.0,
        strength: 1.0,
        weight: 1.0,
        mode: WeightPaintMode::Paint,
    };
    paint_weights(&mut rig, &positions, 0, &[dab]).expect("paint root");
    for vertex in 0..positions.len() {
        assert!(rig.weights().weight_for(vertex, 0) > 0.99);
    }
    // A dab at a vertex center with full strength reaches the target exactly.
    let target = positions[0];
    let at_vertex = WeightDab {
        center: target,
        radius: 1.0,
        ..dab
    };
    rig.set_weights(0, &[Influence::new(0, 1.0)]).unwrap();
    paint_weights(
        &mut rig,
        &positions,
        0,
        &[WeightDab {
            mode: WeightPaintMode::Erase,
            ..at_vertex
        }],
    )
    .expect("erase only bone");
    assert_eq!(
        rig.weights().weight_for(0, 0),
        1.0,
        "erasing never leaves a vertex unweighted"
    );
    paint_weights(
        &mut rig,
        &positions,
        1,
        &[WeightDab {
            weight: 0.5,
            ..at_vertex
        }],
    )
    .expect("paint child");
    assert!((rig.weights().weight_for(0, 1) - 0.5).abs() < 1e-4);
    assert!((rig.weights().weight_for(0, 0) - 0.5).abs() < 1e-4);
    paint_weights(
        &mut rig,
        &positions,
        0,
        &[WeightDab {
            mode: WeightPaintMode::Erase,
            ..at_vertex
        }],
    )
    .expect("erase root");
    assert_eq!(rig.weights().weight_for(0, 0), 0.0);
    assert_eq!(rig.weights().weight_for(0, 1), 1.0);
    rig.validate(positions.len()).expect("valid after paint");
    assert_eq!(
        paint_weights(&mut rig, &positions, bone_count, &[dab]),
        Err(WeightPaintError::UnknownBone {
            bone: bone_count,
            count: bone_count
        })
    );
    assert!(matches!(
        paint_weights(&mut rig, &positions, 0, &[WeightDab { radius: 0.0, ..dab }]),
        Err(WeightPaintError::Radius { .. })
    ));
}

#[test]
fn pose_deformation_rotates_translates_and_inherits() {
    let mut rig = sample_rig(3);
    let positions = [
        Vec3::ZERO,
        Vec3::new(1.0, 0.0, 0.0),
        Vec3::new(0.2, 2.8, 0.0),
    ];
    rig.set_weights(0, &[Influence::new(0, 1.0)]).unwrap();
    rig.set_weights(1, &[Influence::new(0, 1.0)]).unwrap();
    rig.set_weights(2, &[Influence::new(3, 1.0)]).unwrap();
    let mut pose = Pose::new(rig.skeleton().bone_count());
    assert!(pose.is_rest());
    let rest = rig.deform(&pose, &positions).expect("rest deform");
    for (got, want) in rest.iter().zip(&positions) {
        assert!(got.distance(*want) < 1e-5, "{got:?} != {want:?}");
    }
    pose.set_rotation_degrees(0, Vec3::new(0.0, 90.0, 0.0))
        .expect("root turn");
    let turned = rig.deform(&pose, &positions).expect("turn deform");
    assert!(turned[1].distance(Vec3::new(0.0, 0.0, -1.0)) < 1e-4);
    assert!(
        turned[2].distance(Vec3::new(0.0, 2.8, -0.2)) < 1e-3,
        "child bones inherit the root turn: {:?}",
        turned[2]
    );
    let mut chest_pose = Pose::new(rig.skeleton().bone_count());
    chest_pose
        .set_rotation_degrees(2, Vec3::new(0.0, 0.0, 90.0))
        .expect("chest turn");
    let posed = rig.deform(&chest_pose, &positions).expect("chest deform");
    // Rotating the chest about its local Z axis swings the arm from +X toward
    // +Y around the chest head at (0, 2, 0).
    let expected = Vec3::new(-0.8, 2.2, 0.0);
    assert!(posed[2].distance(expected) < 1e-3, "{:?}", posed[2]);

    pose.set_translation(0, Vec3::new(1.0, 2.0, 3.0))
        .expect("root move");
    let moved = rig.deform(&pose, &positions).expect("moved");
    assert!((moved[1] - (turned[1] + Vec3::new(1.0, 2.0, 3.0))).length() < 1e-4);

    assert_eq!(
        pose.set_rotation_degrees(99, Vec3::ZERO),
        Err(PoseError::UnknownBone { bone: 99, count: 4 })
    );
    assert_eq!(
        pose.set_translation(0, Vec3::NAN),
        Err(PoseError::NonFiniteTranslation { bone: 0 })
    );
    assert_eq!(
        pose.set_rotation(0, glam::Quat::from_xyzw(f32::NAN, 0.0, 0.0, 1.0)),
        Err(PoseError::NonFiniteRotation { bone: 0 })
    );
    let short = Pose::new(2);
    assert!(matches!(
        short.deform_positions(rig.skeleton(), rig.weights(), &positions),
        Err(PoseError::BoneCount { .. })
    ));
    let mut empty = Pose::new(4);
    empty.clear();
    assert!(empty.is_rest());
    let matrices = pose.skin_matrices(rig.skeleton()).expect("matrices");
    assert_eq!(matrices.len(), 4);
}

#[test]
fn transform_rest_moves_bones_with_a_whole_object_transform() {
    let mut rig = sample_rig(2);
    rig.transform_rest(
        Vec3::new(1.0, 0.0, 0.0),
        Vec3::new(2.0, 0.0, 0.0),
        glam::Quat::from_rotation_y(std::f32::consts::FRAC_PI_2),
        2.0,
    )
    .expect("transform");
    // Hips head (0,0,0) has offset (-1,0,0) from pivot (1,0,0). Rotation
    // around Y maps it to (0,0,1); times scale 2 gives (0,0,2); add the pivot
    // and translation gives (3,0,2). The tail (0,1,0) maps to (3,2,2).
    let hips = rig.skeleton().bone(0);
    assert!(hips.head().distance(Vec3::new(3.0, 0.0, 2.0)) < 1e-4);
    assert!(hips.tail().distance(Vec3::new(3.0, 2.0, 2.0)) < 1e-4);
    assert_eq!(rig.weights(), sample_rig(2).weights(), "weights stay");
    assert_eq!(
        rig.transform_rest(Vec3::ZERO, Vec3::ZERO, glam::Quat::IDENTITY, 0.0),
        Err(RigError::Transform)
    );
}

#[test]
fn transform_rest_scaled_scales_each_axis_about_the_pivot() {
    let mut rig = sample_rig(2);
    rig.transform_rest_scaled(
        Vec3::new(1.0, 0.0, 0.0),
        Vec3::ZERO,
        glam::Quat::IDENTITY,
        Vec3::new(2.0, 3.0, 1.0),
    )
    .expect("scaled transform");
    // Hips head (0,0,0) is (-1,0,0) from the pivot (1,0,0): x doubles to
    // (-2,0,0); add the pivot gives (-1,0,0). The tail (0,1,0) is (-1,1,0)
    // from the pivot: (-2,3,0); add the pivot gives (-1,3,0).
    let hips = rig.skeleton().bone(0);
    assert!(hips.head().distance(Vec3::new(-1.0, 0.0, 0.0)) < 1e-4);
    assert!(hips.tail().distance(Vec3::new(-1.0, 3.0, 0.0)) < 1e-4);
    assert_eq!(
        rig.transform_rest_scaled(
            Vec3::ZERO,
            Vec3::ZERO,
            glam::Quat::IDENTITY,
            Vec3::new(1.0, 0.0, 1.0)
        ),
        Err(RigError::Transform)
    );
}

#[test]
fn connected_bone_edits_move_joints_and_keep_the_tree_joined() {
    let mut skeleton = Skeleton::new();
    skeleton
        .add_bone("root", None, Vec3::ZERO, Vec3::Y)
        .expect("root");
    skeleton
        .add_bone("child", Some(0), Vec3::Y, Vec3::Y * 2.0)
        .expect("child");
    skeleton
        .add_bone("sibling", Some(0), Vec3::Y, Vec3::new(1.0, 1.0, 0.0))
        .expect("sibling");
    skeleton
        .add_bone(
            "grandchild",
            Some(1),
            Vec3::Y * 2.0,
            Vec3::new(0.0, 3.0, 0.0),
        )
        .expect("grandchild");
    for index in 1..skeleton.bone_count() {
        assert!(skeleton.is_connected(index));
    }

    // Dragging a tail carries the connected children's heads with it.
    skeleton
        .edit_bone_connected(0, BoneEditPart::Tail, Vec3::Y, Vec3::new(0.5, 1.0, 0.0))
        .expect("tail drag");
    assert_eq!(skeleton.bone(0).tail(), Vec3::new(0.5, 1.0, 0.0));
    assert_eq!(skeleton.bone(1).head(), Vec3::new(0.5, 1.0, 0.0));
    assert_eq!(skeleton.bone(2).head(), Vec3::new(0.5, 1.0, 0.0));
    assert_eq!(skeleton.bone(1).tail(), Vec3::Y * 2.0);

    // Dragging a connected head moves the parent's tail and its siblings.
    skeleton
        .edit_bone_connected(
            1,
            BoneEditPart::Head,
            Vec3::new(0.4, 1.1, 0.0),
            Vec3::Y * 2.0,
        )
        .expect("head drag");
    assert_eq!(skeleton.bone(0).tail(), Vec3::new(0.4, 1.1, 0.0));
    assert_eq!(skeleton.bone(1).head(), Vec3::new(0.4, 1.1, 0.0));
    assert_eq!(skeleton.bone(2).head(), Vec3::new(0.4, 1.1, 0.0));
    assert_eq!(skeleton.bone(0).head(), Vec3::ZERO);

    // A whole-bone drag moves the subtree and the attached parent joint.
    let delta = Vec3::new(0.0, 0.0, 0.25);
    let child_head = skeleton.bone(1).head();
    let child_tail = skeleton.bone(1).tail();
    let grand_head = skeleton.bone(3).head();
    let grand_tail = skeleton.bone(3).tail();
    let parent_tail = skeleton.bone(0).tail();
    let sibling_tail = skeleton.bone(2).tail();
    skeleton
        .edit_bone_connected(
            1,
            BoneEditPart::Whole,
            child_head + delta,
            child_tail + delta,
        )
        .expect("whole drag");
    assert_eq!(skeleton.bone(1).head(), child_head + delta);
    assert_eq!(skeleton.bone(1).tail(), child_tail + delta);
    assert_eq!(skeleton.bone(3).head(), grand_head + delta);
    assert_eq!(skeleton.bone(3).tail(), grand_tail + delta);
    assert_eq!(skeleton.bone(0).tail(), parent_tail + delta);
    assert_eq!(skeleton.bone(2).head(), child_head + delta);
    assert_eq!(skeleton.bone(2).tail(), sibling_tail);
    for index in 1..skeleton.bone_count() {
        assert!(skeleton.is_connected(index));
    }

    // A refused edit leaves every bone unchanged.
    let before = skeleton.clone();
    let child_tail = skeleton.bone(1).tail();
    assert!(
        skeleton
            .edit_bone_connected(0, BoneEditPart::Tail, Vec3::Y, child_tail)
            .is_err(),
        "a zero-length child is refused"
    );
    assert_eq!(skeleton, before);
}

#[test]
fn pose_world_rotation_turns_a_bone_around_its_posed_head() {
    let mut rig = Rig::new(2);
    rig.add_bone("root", None, Vec3::ZERO, Vec3::Y)
        .expect("root");
    rig.add_bone("child", Some(0), Vec3::Y, Vec3::Y * 2.0)
        .expect("child");
    rig.set_weights(0, &[Influence::new(0, 1.0)])
        .expect("root weight");
    rig.set_weights(1, &[Influence::new(1, 1.0)])
        .expect("child weight");
    let positions = [Vec3::new(0.2, 0.5, 0.0), Vec3::new(0.2, 1.5, 0.0)];
    let mut pose = Pose::new(2);
    pose.rotate_bone_world(
        rig.skeleton(),
        0,
        glam::Quat::from_rotation_z(std::f32::consts::FRAC_PI_2),
    )
    .expect("world rotate");
    let world = pose.world_matrices(rig.skeleton()).expect("world matrices");
    let root_tail = world[0].transform_point3(Vec3::Y);
    let child_tail = world[1].transform_point3(Vec3::Y);
    assert!(root_tail.distance(Vec3::new(-1.0, 0.0, 0.0)) < 1e-4);
    assert!(child_tail.distance(Vec3::new(-2.0, 0.0, 0.0)) < 1e-4);
    let deformed = rig.deform(&pose, &positions).expect("deformed");
    assert!(
        deformed[0].distance(Vec3::new(-0.5, 0.2, 0.0)) < 1e-4,
        "root-weighted vertex follows: {:?}",
        deformed[0]
    );
    assert!(
        deformed[1].distance(Vec3::new(-1.5, 0.2, 0.0)) < 1e-4,
        "child-weighted vertex follows: {:?}",
        deformed[1]
    );

    let mut moved = Pose::new(2);
    moved
        .translate_bone_world(rig.skeleton(), 0, Vec3::new(0.5, 0.0, 0.0))
        .expect("world move");
    let root_head = super::posed_bone_head(&rig, &moved, 0).expect("head");
    assert!(root_head.distance(Vec3::new(0.5, 0.0, 0.0)) < 1e-4);
}
