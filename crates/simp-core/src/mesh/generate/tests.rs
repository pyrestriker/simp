use super::*;
use crate::hair::HairModel;
use crate::mesh::FaceId;

#[test]
fn every_kind_passes_check_for_several_seeds_and_sizes() {
    for kind in KINDS {
        for seed in [0, 1, 2, 7, 42] {
            for size in [0.1, 1.0, 2.0] {
                let mesh = generate(kind, seed, size)
                    .unwrap_or_else(|error| panic!("{kind} seed {seed} size {size}: {error}"));
                let report = check::check(&mesh, &Hair::default());
                assert!(
                    report.ok,
                    "{kind} seed {seed} size {size}: {:?}",
                    report.problems
                );
                assert_eq!(report.boundary_edges, 0, "{kind} has a hole");
                assert_eq!(report.non_manifold_edges, 0, "{kind} is non-manifold");
                assert_eq!(report.flipped_edges, 0, "{kind} has flipped edges");
                assert_eq!(report.non_planar_faces, 0, "{kind} has a non-planar face");
                assert_eq!(report.inside_out_components, 0, "{kind} is inside out");
                assert_eq!(report.zero_volume_components, 0, "{kind} has zero volume");
                assert_eq!(report.loose_verts, 0, "{kind} has loose vertices");
                assert_eq!(
                    report.zero_area_triangles, 0,
                    "{kind} has zero-area triangles"
                );
                let (min, _) = mesh.bounds().expect("bounds");
                assert!(min.y.abs() < 1e-4, "{kind} does not sit on the ground");
                assert!(mesh.triangle_count() < 4000, "{kind} is not low-poly");
            }
        }
    }
}

#[test]
fn high_poly_is_denser_and_check_clean() {
    assert_eq!(PolyCount::from_name("LOW"), Some(PolyCount::Low));
    assert_eq!(PolyCount::from_name("High"), Some(PolyCount::High));
    assert_eq!(PolyCount::from_name("ultra"), None);
    assert_eq!(PolyCount::default(), PolyCount::Low);
    assert_eq!(PolyCount::Low.name(), "low");
    assert_eq!(PolyCount::High.name(), "high");
    for kind in KINDS {
        let low = generate(kind, 7, 1.0).expect("low");
        let high = generate_with_poly(kind, 7, 1.0, PolyCount::High).expect("high");
        assert_eq!(
            low,
            generate_with_poly(kind, 7, 1.0, PolyCount::Low).expect("low again"),
            "{kind}: low is the default budget"
        );
        assert!(
            high.triangle_count() > low.triangle_count(),
            "{kind}: high poly has {} tris, low has {}",
            high.triangle_count(),
            low.triangle_count()
        );
        let report = check::check(&high, &Hair::default());
        assert!(report.ok, "{kind} high: {:?}", report.problems);
        assert_eq!(report.boundary_edges, 0, "{kind} high has a hole");
        assert_eq!(report.non_manifold_edges, 0, "{kind} high is non-manifold");
        assert_eq!(
            report.non_planar_faces, 0,
            "{kind} high has a non-planar face"
        );
        assert_eq!(report.zero_area_triangles, 0, "{kind} high has a zero area");
        assert!(
            high.triangle_count() < 8000,
            "{kind} high poly is too dense: {}",
            high.triangle_count()
        );
        let (min, _) = high.bounds().expect("bounds");
        assert!(min.y.abs() < 1e-4, "{kind} high does not sit on the ground");
    }
}

#[test]
fn same_seed_is_deterministic_and_seeds_vary() {
    for kind in KINDS {
        let first = generate(kind, 7, 1.0).expect("first");
        let second = generate(kind, 7, 1.0).expect("second");
        assert_eq!(first, second, "{kind} must be deterministic");
        let other = generate(kind, 8, 1.0).expect("other seed");
        assert_ne!(first, other, "{kind} should vary with the seed");
    }
}

/// Relative shape change between two meshes: RMS vertex movement over mean
/// diameter when topologies match, otherwise the largest relative bounds change.
fn shape_change(
    points_a: &[Vec3],
    bounds_a: (Vec3, Vec3),
    points_b: &[Vec3],
    bounds_b: (Vec3, Vec3),
) -> f32 {
    if points_a.len() == points_b.len() {
        let count = points_a.len() as f32;
        let sum: f32 = points_a
            .iter()
            .zip(points_b)
            .map(|(p, q)| p.distance_squared(*q))
            .sum();
        let rms = (sum / count).sqrt();
        let diameter = 0.5 * (bounds_a.0.distance(bounds_a.1) + bounds_b.0.distance(bounds_b.1));
        rms / diameter
    } else {
        let ext_a = bounds_a.1 - bounds_a.0;
        let ext_b = bounds_b.1 - bounds_b.0;
        let mut relative: f32 = 0.0;
        for (x, y) in [(ext_a.x, ext_b.x), (ext_a.y, ext_b.y), (ext_a.z, ext_b.z)] {
            let high = x.max(y);
            if high > 1e-6 {
                relative = relative.max((x - y).abs() / high);
            }
        }
        relative
    }
}

#[test]
fn every_kind_changes_shape_clearly_with_the_seed() {
    let seeds = [0, 1, 2, 7, 42];
    for kind in KINDS {
        let meshes: Vec<Mesh> = seeds
            .iter()
            .map(|seed| {
                generate(kind, *seed, 1.0)
                    .unwrap_or_else(|error| panic!("{kind} seed {seed}: {error}"))
            })
            .collect();
        let points: Vec<Vec<Vec3>> = meshes
            .iter()
            .map(|mesh| mesh.positions().collect())
            .collect();
        let bounds: Vec<(Vec3, Vec3)> = meshes
            .iter()
            .map(|mesh| mesh.bounds().expect("bounds"))
            .collect();
        let mut total = 0.0f32;
        let mut pairs = 0usize;
        let mut min_same_count = f32::INFINITY;
        for a in 0..seeds.len() {
            for b in (a + 1)..seeds.len() {
                let relative = shape_change(&points[a], bounds[a], &points[b], bounds[b]);
                if points[a].len() == points[b].len() {
                    min_same_count = min_same_count.min(relative);
                }
                total += relative;
                pairs += 1;
            }
        }
        let average = total / pairs as f32;
        assert!(
            average > 0.03,
            "{kind}: seeds look too alike: average change {:.2}%",
            100.0 * average
        );
        if min_same_count.is_finite() {
            assert!(
                min_same_count > 0.012,
                "{kind}: a same-topology seed pair looks too alike: {:.2}%",
                100.0 * min_same_count
            );
        }
    }
}

/// Smallest and largest value among `values`.
fn min_max(values: impl IntoIterator<Item = f32>) -> (f32, f32) {
    let mut min = f32::INFINITY;
    let mut max = f32::NEG_INFINITY;
    for value in values {
        min = min.min(value);
        max = max.max(value);
    }
    (min, max)
}

/// Bounding box of each closed mesh part (loose parts are not welded).
fn part_bounds(mesh: &Mesh) -> Vec<(Vec3, Vec3)> {
    let face_parts = mesh.face_parts();
    let count = face_parts
        .iter()
        .copied()
        .max()
        .map_or(0, |part| part as usize + 1);
    let mut bounds = vec![(Vec3::splat(f32::INFINITY), Vec3::splat(f32::NEG_INFINITY)); count];
    for (face, part) in face_parts.iter().enumerate() {
        let (min, max) = &mut bounds[*part as usize];
        for vert in mesh.face_verts(FaceId::new(face as u32)) {
            let pos = mesh.position(vert);
            *min = (*min).min(pos);
            *max = (*max).max(pos);
        }
    }
    bounds
}

/// True when two bounding boxes overlap after a small margin.
fn boxes_overlap(a: &(Vec3, Vec3), b: &(Vec3, Vec3)) -> bool {
    const MARGIN: f32 = 0.002;
    a.0.x <= b.1.x + MARGIN
        && b.0.x <= a.1.x + MARGIN
        && a.0.y <= b.1.y + MARGIN
        && b.0.y <= a.1.y + MARGIN
        && a.0.z <= b.1.z + MARGIN
        && b.0.z <= a.1.z + MARGIN
}

/// Check that at least `min_planted` feet touch the ground and no closed
/// part floats apart. A mesh with one closed part is attached by definition.
fn check_planted_parts(kind: &str, seed: u32, poly: &str, mesh: &Mesh, min_planted: usize) {
    let (min, _) = mesh.bounds().expect("bounds");
    assert!(min.y.abs() < 1e-4, "{kind} {poly} seed {seed} grounded");
    let parts = part_bounds(mesh);
    let planted = parts.iter().filter(|(min, _)| min.y < 0.002).count();
    assert!(
        planted >= min_planted,
        "{kind} {poly} seed {seed}: only {planted} parts touch the ground (need {min_planted})"
    );
    if parts.len() < 2 {
        return;
    }
    for (index, bounds) in parts.iter().enumerate() {
        let overlaps = parts
            .iter()
            .enumerate()
            .any(|(other, other_bounds)| other != index && boxes_overlap(bounds, other_bounds));
        assert!(
            overlaps,
            "{kind} {poly} seed {seed}: part {index} is detached"
        );
    }
}

const CHECK_SEEDS: [u32; 26] = [
    0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 42, 99,
];

#[test]
fn bear_and_cat_vary_body_head_and_limb_proportions() {
    for kind in ["cat", "bear"] {
        let mut extents: Vec<[f32; 3]> = Vec::new();
        let mut points: Vec<Vec<Vec3>> = Vec::new();
        let mut bounds = Vec::new();
        for seed in CHECK_SEEDS {
            let asset = generate_asset(kind, seed, 1.0, PolyCount::Low)
                .unwrap_or_else(|error| panic!("{kind} seed {seed}: {error}"));
            let high = generate_asset(kind, seed, 1.0, PolyCount::High)
                .unwrap_or_else(|error| panic!("{kind} high seed {seed}: {error}"));
            assert!(asset.hair.is_some(), "{kind} seed {seed} lost fur");
            assert!(high.hair.is_some(), "{kind} high seed {seed} lost fur");
            for (poly, generated) in [("Low", &asset), ("High", &high)] {
                check_planted_parts(kind, seed, poly, &generated.mesh, 4);
            }
            let (min, max) = asset.mesh.bounds().expect("bounds");
            extents.push([max.x - min.x, max.y - min.y, max.z - min.z]);
            points.push(asset.mesh.positions().collect());
            bounds.push((min, max));
        }
        for axis in 0..3 {
            let (min, max) = min_max(extents.iter().map(|extent| extent[axis]));
            assert!(
                max / min > 1.3,
                "{kind} axis {axis} extent is too fixed: {min}..{max}"
            );
        }
        for (num, den, name) in [(1, 0, "height/width"), (2, 0, "depth/width")] {
            let (min, max) = min_max(extents.iter().map(|extent| extent[num] / extent[den]));
            assert!(
                max / min > 1.3,
                "{kind} {name} ratio is too fixed: {min}..{max}"
            );
        }
        let mut total = 0.0f32;
        let mut pairs = 0usize;
        let mut min_pair = f32::INFINITY;
        for a in 0..CHECK_SEEDS.len() {
            for b in (a + 1)..CHECK_SEEDS.len() {
                assert_eq!(
                    points[a].len(),
                    points[b].len(),
                    "{kind} keeps one topology"
                );
                let relative = shape_change(&points[a], bounds[a], &points[b], bounds[b]);
                total += relative;
                pairs += 1;
                min_pair = min_pair.min(relative);
            }
        }
        let average = total / pairs as f32;
        assert!(
            average > 0.05,
            "{kind} seeds look too alike: average change {:.2}%",
            100.0 * average
        );
        assert!(
            min_pair > 0.025,
            "{kind} closest seed pair looks too alike: {:.2}%",
            100.0 * min_pair
        );
    }
}

#[test]
fn other_quadrupeds_plant_feet_and_keep_parts_attached() {
    for (kind, feet) in [
        ("dog", 4),
        ("fox", 4),
        ("koala", 2),
        ("capybara", 4),
        ("quadruped", 4),
    ] {
        for seed in CHECK_SEEDS {
            for (poly, count) in [("Low", PolyCount::Low), ("High", PolyCount::High)] {
                let asset = generate_asset(kind, seed, 1.0, count)
                    .unwrap_or_else(|error| panic!("{kind} {poly} seed {seed}: {error}"));
                check_planted_parts(kind, seed, poly, &asset.mesh, feet);
            }
        }
    }
}

#[test]
fn bipeds_and_critters_plant_feet_and_keep_parts_attached() {
    for (kind, planted) in [
        ("biped", 2),
        ("biped_man", 2),
        ("biped_woman", 2),
        ("biped_sasquatch", 2),
        ("biped_alien", 1),
        ("snake", 1),
        ("spider", 8),
        ("insect", 6),
        ("bird", 2),
    ] {
        for seed in CHECK_SEEDS {
            for (poly, count) in [("Low", PolyCount::Low), ("High", PolyCount::High)] {
                let asset = generate_asset(kind, seed, 1.0, count)
                    .unwrap_or_else(|error| panic!("{kind} {poly} seed {seed}: {error}"));
                check_planted_parts(kind, seed, poly, &asset.mesh, planted);
            }
        }
    }
}

#[test]
fn sea_life_plant_bases_and_keep_parts_attached() {
    for (kind, planted) in [
        ("coral", 1),
        ("shell", 1),
        ("spiral_shell", 1),
        ("fish", 1),
        ("octopus", 8),
        ("squid", 2),
    ] {
        for seed in CHECK_SEEDS {
            for (poly, count) in [("Low", PolyCount::Low), ("High", PolyCount::High)] {
                let asset = generate_asset(kind, seed, 1.0, count)
                    .unwrap_or_else(|error| panic!("{kind} {poly} seed {seed}: {error}"));
                check_planted_parts(kind, seed, poly, &asset.mesh, planted);
            }
        }
    }
}

#[test]
fn plants_trees_and_fungi_plant_bases_and_keep_parts_attached() {
    for (kind, planted) in [
        ("plant", 1),
        ("fern", 5),
        ("bushy_tree", 1),
        ("leafy_tree", 1),
        ("pine", 1),
        ("mushroom", 3),
    ] {
        for seed in CHECK_SEEDS {
            for (poly, count) in [("Low", PolyCount::Low), ("High", PolyCount::High)] {
                let asset = generate_asset(kind, seed, 1.0, count)
                    .unwrap_or_else(|error| panic!("{kind} {poly} seed {seed}: {error}"));
                check_planted_parts(kind, seed, poly, &asset.mesh, planted);
            }
        }
    }
}

#[test]
fn leafy_tree_seeds_make_different_trees() {
    let seeds = [0, 1, 2, 7, 42];
    let mut counts = Vec::new();
    let mut depths = Vec::new();
    let mut leaf_lengths = Vec::new();
    for seed in seeds {
        let asset = generate_asset("leafy_tree", seed, 1.0, PolyCount::Low).expect("leafy tree");
        counts.push(asset.mesh.positions().count());
        let (min, max) = asset.mesh.bounds().expect("bounds");
        depths.push(max.z - min.z);
        let hair = asset.hair.expect("foliage");
        leaf_lengths.push(hair.settings().length);
    }
    counts.sort_unstable();
    counts.dedup();
    assert!(
        counts.len() >= 2,
        "leafy trees should vary branch count: {counts:?}"
    );
    let min_depth = depths.iter().copied().fold(f32::INFINITY, f32::min);
    let max_depth = depths.iter().copied().fold(0.0f32, f32::max);
    assert!(
        max_depth > min_depth * 1.25,
        "leafy trees should vary crown spread: {min_depth}..{max_depth}"
    );
    leaf_lengths.sort_by(f32::total_cmp);
    leaf_lengths.dedup_by(|a, b| (*a - *b).abs() < 1e-4);
    assert!(
        leaf_lengths.len() >= 3,
        "leafy trees should vary leaf length: {leaf_lengths:?}"
    );
}

#[test]
fn unknown_kind_and_bad_size_are_refused() {
    assert!(generate("dragon", 0, 1.0).is_err());
    assert!(generate("tree", 0, f32::NAN).is_err());
    let minimum = generate("tree", 0, 0.05).expect("minimum size");
    assert_eq!(
        generate("tree", 0, 0.0).expect("zero clamps to minimum"),
        minimum
    );
    assert_eq!(
        generate("tree", 0, -2.0).expect("negative clamps to minimum"),
        minimum
    );
    let maximum = generate("tree", 0, 100.0).expect("maximum size");
    assert_eq!(
        generate("tree", 0, 1000.0).expect("large clamps to maximum"),
        maximum
    );
}

#[test]
fn distinct_seeds_never_share_a_stream() {
    let zero = generate("tree", 0, 1.0).expect("seed zero");
    let old_remap = generate("tree", 0x9e37_79b9, 1.0).expect("old remap seed");
    assert_ne!(zero, old_remap);
    let max = generate("tree", u32::MAX, 1.0).expect("max seed");
    assert_ne!(zero, max);
    assert_ne!(old_remap, max);
}

#[test]
fn bushy_tree_is_the_old_tree_and_has_no_hair() {
    for seed in [0, 7, 42] {
        assert_eq!(
            generate("tree", seed, 1.0).expect("alias"),
            generate("bushy_tree", seed, 1.0).expect("renamed")
        );
    }
    let asset = generate_asset("bushy_tree", 7, 1.0, PolyCount::Low).expect("bushy");
    assert!(asset.hair.is_none());
    let leafy = generate_asset("leafy_tree", 7, 1.0, PolyCount::Low).expect("leafy");
    assert!(leafy.hair.is_some());
}

#[test]
fn leafy_tree_grows_leaf_hair_on_branch_ends() {
    for seed in [0, 7, 42] {
        let asset = generate_asset("leafy_tree", seed, 1.0, PolyCount::Low).expect("leafy tree");
        let hair = asset.hair.as_ref().expect("foliage hair");
        assert_eq!(hair.settings().model, HairModel::Leaves);
        assert_eq!(hair.settings().segments, 4);
        assert_eq!(hair.guide_count(), 96);
        assert_eq!(hair.triangle_count(), 96 * 8);
        assert!(hair.ribbon_problem().is_none());
        let report = check::check(&asset.mesh, hair);
        assert!(
            report.ok,
            "leafy tree seed {seed} check failed: {:?}",
            report.problems
        );
        assert_eq!(report.boundary_edges, 0);
        assert!(report.hair_triangles > 0, "leafy tree needs leaf ribbons");
        let mut sum_radial = 0.0f32;
        let mut max_y = 0.0f32;
        let mut min_y = f32::INFINITY;
        for guide in hair.guides() {
            let root = guide.root();
            assert!(root.is_finite());
            sum_radial += (root.x * root.x + root.z * root.z).sqrt();
            max_y = max_y.max(root.y);
            min_y = min_y.min(root.y);
            let tip = guide.tip();
            assert!(tip.is_finite());
            assert!(
                tip.distance(root) > 0.05,
                "each leaf should extend from its root"
            );
        }
        let mean_radial = sum_radial / hair.guide_count() as f32;
        assert!(
            mean_radial > 0.15,
            "leaves should sit out on the branch ends, not the trunk: {mean_radial}"
        );
        assert!(
            min_y > 0.20,
            "leaves should start above the trunk base: {min_y}"
        );
        assert!(
            max_y > 0.60,
            "leaves should reach the top branch ends: {max_y}"
        );

        let small = generate_asset("leafy_tree", seed, 0.25, PolyCount::Low).expect("small");
        let small_hair = small.hair.expect("small foliage");
        assert_eq!(small_hair.guide_count(), 96);
        assert!(small_hair.settings().length < hair.settings().length);
        assert!(small_hair.settings().width < hair.settings().width);
        assert_eq!(
            hair,
            &hair_for_same_seed(seed),
            "leafy hair must be deterministic"
        );
    }
}

fn hair_for_same_seed(seed: u32) -> Hair {
    generate_asset("leafy_tree", seed, 1.0, PolyCount::Low)
        .expect("leafy repeat")
        .hair
        .expect("foliage repeat")
}

#[test]
fn alien_seeds_make_very_different_aliens() {
    let mut meshes = Vec::new();
    let mut widths = Vec::new();
    for seed in 0..24 {
        let mesh = generate("biped_alien", seed, 1.0)
            .unwrap_or_else(|error| panic!("alien seed {seed}: {error}"));
        let report = check::check(&mesh, &Hair::default());
        assert!(report.ok, "alien seed {seed}: {:?}", report.problems);
        let (min, max) = mesh.bounds().expect("bounds");
        assert!(min.y.abs() < 1e-4, "alien seed {seed} sits on the ground");
        widths.push(max.x - min.x);
        meshes.push(mesh);
    }
    let mut tris: Vec<usize> = meshes.iter().map(|mesh| mesh.triangle_count()).collect();
    tris.sort_unstable();
    tris.dedup();
    assert!(
        tris.len() >= 8,
        "alien seeds should vary body parts a lot: {} distinct triangle counts",
        tris.len()
    );
    let min_w = widths.iter().copied().fold(f32::INFINITY, f32::min);
    let max_w = widths.iter().copied().fold(0.0f32, f32::max);
    assert!(
        max_w > min_w * 1.8,
        "alien seeds should vary width a lot: {min_w}..{max_w}"
    );
    for seed in 0..8 {
        assert_ne!(
            generate("biped_alien", seed, 1.0).expect("alien"),
            generate("biped_alien", seed + 1, 1.0).expect("next alien"),
            "neighbouring alien seeds should not match"
        );
    }
}

#[test]
fn furry_generators_grow_clean_fur_coats_and_carpet_hair() {
    let furry = [
        "biped",
        "biped_sasquatch",
        "quadruped",
        "dog",
        "cat",
        "bear",
        "fox",
        "koala",
        "capybara",
        "carpet",
    ];
    for kind in KINDS {
        let asset = generate_asset(kind, 5, 1.0, PolyCount::Low).expect(kind);
        if *kind == "leafy_tree" {
            assert_eq!(
                asset.hair.expect("leaves").settings().model,
                HairModel::Leaves
            );
            continue;
        }
        if !furry.contains(kind) {
            assert!(asset.hair.is_none(), "{kind} should not grow fur");
            continue;
        }
        let hair = asset
            .hair
            .as_ref()
            .unwrap_or_else(|| panic!("{kind} needs fur"));
        assert_eq!(hair.settings().model, HairModel::Fur, "{kind}");
        assert!(
            hair.guide_count() >= 300,
            "{kind} fur count {}",
            hair.guide_count()
        );
        assert_eq!(
            asset,
            generate_asset(kind, 5, 1.0, PolyCount::Low).expect(kind),
            "{kind} fur is deterministic"
        );
        let report = check::check(&asset.mesh, hair);
        assert!(report.ok, "{kind} fur: {:?}", report.problems);
        assert!(report.hair_triangles > 0, "{kind} fur has triangles");
        let high = generate_asset(kind, 5, 1.0, PolyCount::High).expect(kind);
        let high_hair = high.hair.as_ref().expect("high fur");
        assert_eq!(high_hair.settings().model, HairModel::Fur, "{kind} high");
        let high_report = check::check(&high.mesh, high_hair);
        assert!(
            high_report.ok,
            "{kind} high fur fails check: {:?}",
            high_report.problems
        );
    }
    let carpet = generate_asset("carpet", 3, 1.0, PolyCount::Low).expect("carpet");
    let hair = carpet.hair.as_ref().expect("carpet fur");
    let (_, top) = carpet.mesh.bounds().expect("carpet bounds");
    for guide in hair.guides() {
        assert!(
            guide.root().y > top.y - 0.02,
            "carpet fur roots sit on the top face"
        );
    }
    assert!(generate_asset("carpet", 3, 0.05, PolyCount::Low).is_ok());
    assert!(generate_asset("carpet", 3, 100.0, PolyCount::Low).is_ok());

    // A bare spot skips faces and drops roots inside it (eyes and noses).
    let dog = generate("dog", 5, 1.0).expect("dog");
    let style = fur_style("dog").expect("dog style");
    let clear = fur_hair(&dog, &style, &[], 5, 1.0).expect("clear fur");
    assert_eq!(clear.guide_count(), style.guide_count());
    let spot = Vec3::new(0.0, 0.45, 0.0);
    let masked = fur_hair(&dog, &style, &[(spot, 0.12)], 5, 1.0).expect("masked fur");
    assert!(masked.guide_count() > 0);
    assert!(masked.guide_count() < clear.guide_count());
    assert!(
        masked
            .guides()
            .iter()
            .all(|guide| guide.root().distance(spot) >= 0.12)
    );
}

#[test]
fn new_categories_have_their_generators() {
    for kind in [
        "platform",
        "stepped_platform",
        "ramp_platform",
        "round_platform",
        "floating_platform",
        "bridge_platform",
        "rock",
        "boulder",
        "crystal_cluster",
        "gem",
        "geode",
        "ore_cluster",
        "hammer",
        "wrench",
        "screwdriver",
        "saw",
        "axe",
        "shovel",
        "pickaxe",
        "house",
        "cabin",
        "shed",
        "tower",
        "shop",
        "barn",
        "desk",
        "office_chair",
        "filing_cabinet",
        "computer",
        "printer",
        "bookshelf",
        "desk_lamp",
        "door",
        "window",
        "stairs",
        "fireplace",
        "kitchen_counter",
        "bed",
        "sofa",
        "carpet",
        "wall_lamp",
        "mug",
        "plate",
        "book",
        "lamp",
        "clock",
        "bucket",
        "backpack",
        "umbrella",
        "biped_man",
        "biped_woman",
        "biped_sasquatch",
        "biped_alien",
        "dog",
        "cat",
        "bear",
        "fox",
        "koala",
        "capybara",
    ] {
        assert!(KINDS.contains(&kind), "missing generator kind {kind}");
        let mesh = generate(kind, 11, 1.0).unwrap_or_else(|error| panic!("{kind}: {error}"));
        assert!(!mesh.is_empty(), "{kind} is empty");
    }
}
