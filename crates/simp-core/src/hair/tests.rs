use glam::{Quat, Vec2, Vec3};

use super::*;
use crate::mesh::{FaceId, Mesh, Selection, primitives};

fn cube() -> Mesh {
    primitives::cube(1.0)
}

fn settings(count: usize, seed: u32) -> HairSettings {
    HairSettings {
        count,
        seed,
        ..HairSettings::default()
    }
}

/// True when `p` lies on the plane of `face` and inside its polygon.
fn point_on_face(mesh: &Mesh, face: FaceId, p: Vec3) -> bool {
    let normal = mesh.face_normal(face);
    let centre = mesh.face_centroid(face);
    if normal.dot(p - centre).abs() > 1e-4 {
        return false;
    }
    let u = if normal.x.abs() < 0.9 {
        Vec3::X
    } else {
        Vec3::Y
    }
    .cross(normal)
    .normalize_or_zero();
    let v = normal.cross(u);
    let poly: Vec<Vec2> = mesh
        .face_positions(face)
        .iter()
        .map(|q| Vec2::new((*q - centre).dot(u), (*q - centre).dot(v)))
        .collect();
    let point = Vec2::new((p - centre).dot(u), (p - centre).dot(v));
    let mut inside = false;
    for (i, a) in poly.iter().enumerate() {
        let b = poly[(i + 1) % poly.len()];
        if ((a.y > point.y) != (b.y > point.y))
            && point.x < (b.x - a.x) * (point.y - a.y) / (b.y - a.y) + a.x
        {
            inside = !inside;
        }
    }
    inside
}

fn straight_hair(settings: HairSettings) -> Hair {
    let mut hair = Hair::new(settings);
    let points = (0..=settings.segments)
        .map(|i| Vec3::Y * (settings.length * i as f32 / settings.segments as f32))
        .collect();
    hair.guides_mut().push(Guide {
        points,
        root_normal: Vec3::Y,
    });
    hair
}

#[test]
fn grow_puts_roots_on_the_selected_face() {
    let mesh = cube();
    let face = FaceId::new(0);
    let normal = mesh.face_normal(face);
    let mut hair = Hair::new(HairSettings {
        segments: 4,
        ..settings(32, 7)
    });
    let added = hair.grow(&mesh, &Selection::faces([face])).expect("grow");
    assert_eq!(added, 32);
    assert_eq!(hair.guide_count(), 32);
    assert_eq!(hair.triangle_count(), 32 * 4 * 2);
    for guide in hair.guides() {
        assert_eq!(guide.points.len(), 5);
        assert_eq!(guide.segments(), 4);
        assert!(point_on_face(&mesh, face, guide.root()));
        assert!(guide.root_normal.dot(normal) > 0.999);
        let expected = guide.root() + normal * hair.settings().length;
        assert!(guide.tip().distance(expected) < 1e-5);
    }
    let ribbons = hair.ribbons();
    assert_eq!(ribbons.triangle_count(), hair.triangle_count());
    assert_eq!(ribbons.positions.len(), 32 * 5 * 2);
    assert_eq!(ribbons.normals.len(), ribbons.positions.len());
    assert!(
        ribbons
            .positions
            .iter()
            .all(|p| p.iter().all(|v| v.is_finite()))
    );

    hair.clear();
    assert!(hair.is_empty());
    assert_eq!(hair.triangle_count(), 0);
}

#[test]
fn grow_is_deterministic_and_the_seed_changes_the_roots() {
    let mesh = cube();
    let selection = Selection::faces([FaceId::new(0)]);
    let mut first = Hair::new(settings(24, 42));
    let mut second = Hair::new(settings(24, 42));
    first.grow(&mesh, &selection).expect("grow");
    second.grow(&mesh, &selection).expect("grow");
    assert_eq!(first, second);

    let mut other = Hair::new(settings(24, 43));
    other.grow(&mesh, &selection).expect("grow");
    assert_ne!(first, other);
    assert!(
        first
            .guides()
            .iter()
            .zip(other.guides())
            .any(|(a, b)| a.root().distance(b.root()) > 1e-5)
    );
}

#[test]
fn grow_spreads_roots_over_every_selected_face() {
    let mesh = cube();
    let selection = Selection::all(&mesh, crate::mesh::Mode::Face);
    let mut hair = Hair::new(settings(12, 3));
    hair.grow(&mesh, &selection).expect("grow");
    assert_eq!(hair.guide_count(), 12);

    for face in 0..mesh.face_count() {
        let face = FaceId::new(face as u32);
        let count = hair
            .guides()
            .iter()
            .filter(|guide| point_on_face(&mesh, face, guide.root()))
            .count();
        assert!(count >= 1, "face {face:?} got no roots");
    }
}

#[test]
fn grow_handles_a_concave_face() {
    // An L-shaped face on the XZ plane, with its normal along +Y.
    let positions = vec![
        Vec3::new(0.0, 0.0, 0.0),
        Vec3::new(0.0, 0.0, 2.0),
        Vec3::new(1.0, 0.0, 2.0),
        Vec3::new(1.0, 0.0, 1.0),
        Vec3::new(2.0, 0.0, 1.0),
        Vec3::new(2.0, 0.0, 0.0),
    ];
    let mesh = Mesh::from_polygons(positions, vec![vec![0, 1, 2, 3, 4, 5]]).expect("L face");
    assert!(mesh.face_normal(FaceId::new(0)).dot(Vec3::Y) > 0.99);
    let mut hair = Hair::new(settings(40, 5));
    hair.grow(&mesh, &Selection::default()).expect("grow");
    assert_eq!(hair.guide_count(), 40);
    for guide in hair.guides() {
        let p = guide.root();
        assert!(p.y.abs() < 1e-5, "root is off the face: {p:?}");
        assert!(
            (0.0..=2.0).contains(&p.x) && (0.0..=2.0).contains(&p.z),
            "root is outside the L: {p:?}"
        );
        assert!(
            !(p.x > 1.0 && p.z > 1.0),
            "root is in the missing corner: {p:?}"
        );
    }
}

#[test]
fn grow_refuses_the_cap_and_bad_settings_without_a_change() {
    let mesh = cube();
    let mut hair = Hair::new(settings(MAX_GUIDES, 1));
    hair.grow(&mesh, &Selection::default()).expect("grow");
    assert_eq!(hair.guide_count(), MAX_GUIDES);
    let before = hair.guides().to_vec();
    hair.settings_mut().count = 1;
    assert!(hair.grow(&mesh, &Selection::default()).is_err());
    assert_eq!(hair.guides(), before.as_slice());

    for bad in [
        HairSettings {
            count: 0,
            ..HairSettings::default()
        },
        HairSettings {
            segments: 1,
            ..HairSettings::default()
        },
        HairSettings {
            length: 0.0,
            ..HairSettings::default()
        },
        HairSettings {
            width: 0.0,
            ..HairSettings::default()
        },
        HairSettings {
            curl: 2.0,
            ..HairSettings::default()
        },
        HairSettings {
            roughness: 2.0,
            ..HairSettings::default()
        },
    ] {
        let mut hair = Hair::new(bad);
        assert!(hair.grow(&mesh, &Selection::default()).is_err());
        assert!(hair.is_empty());
    }

    let mut empty = Hair::new(settings(1, 0));
    assert!(empty.grow(&Mesh::default(), &Selection::default()).is_err());
    assert!(empty.is_empty());
}

#[test]
fn a_second_grow_extends_the_pattern() {
    let mesh = cube();
    let selection = Selection::faces([FaceId::new(0)]);
    let mut hair = Hair::new(settings(16, 9));
    hair.grow(&mesh, &selection).expect("first grow");
    let first: Vec<Guide> = hair.guides().to_vec();
    hair.grow(&mesh, &selection).expect("second grow");
    assert_eq!(hair.guide_count(), 32);
    assert_eq!(&hair.guides()[..16], first.as_slice());
    assert_ne!(hair.guides()[0], hair.guides()[16]);
}

#[test]
fn ribbons_have_two_triangles_per_segment_and_taper() {
    let mut settings = settings(1, 0);
    settings.segments = 4;
    settings.width = 0.01;
    settings.length = 0.2;
    let hair = straight_hair(settings);
    let ribbons = hair.ribbons();
    assert_eq!(ribbons.triangle_count(), 8);
    assert_eq!(ribbons.positions.len(), 10);
    assert_eq!(ribbons.normals.len(), 10);
    assert_eq!(ribbons.indices.len(), 24);

    let root_width =
        Vec3::from_array(ribbons.positions[0]).distance(Vec3::from_array(ribbons.positions[1]));
    let tip_width =
        Vec3::from_array(ribbons.positions[8]).distance(Vec3::from_array(ribbons.positions[9]));
    assert!((root_width - 0.01).abs() < 1e-5, "root width {root_width}");
    assert!((tip_width - 0.002).abs() < 1e-5, "tip width {tip_width}");

    for normal in &ribbons.normals {
        let normal = Vec3::from_array(*normal);
        assert!((normal.length() - 1.0).abs() < 1e-5);
    }
    let first = &ribbons.indices[..3];
    let p = |i: u32| Vec3::from_array(ribbons.positions[i as usize]);
    let face_normal = (p(first[1]) - p(first[0])).cross(p(first[2]) - p(first[0]));
    assert!(face_normal.dot(Vec3::from_array(ribbons.normals[0])) > 0.0);
}

#[test]
fn ribbons_follow_a_bent_guide() {
    let mut settings = settings(1, 0);
    settings.segments = 4;
    settings.length = 0.2;
    let mut hair = Hair::new(settings);
    hair.guides_mut().push(Guide {
        points: vec![
            Vec3::ZERO,
            Vec3::new(0.0, 0.05, 0.0),
            Vec3::new(0.05, 0.1, 0.0),
            Vec3::new(0.1, 0.15, 0.0),
            Vec3::new(0.15, 0.2, 0.0),
        ],
        root_normal: Vec3::Y,
    });
    let ribbons = hair.ribbons();
    assert_eq!(ribbons.triangle_count(), 8);
    assert!(
        ribbons
            .positions
            .iter()
            .all(|p| p.iter().all(|v| v.is_finite()))
    );
    for normal in &ribbons.normals {
        let normal = Vec3::from_array(*normal);
        assert!((normal.length() - 1.0).abs() < 1e-5);
    }
}

#[test]
fn curl_moves_the_ribbon_sideways() {
    let mut flat = settings(1, 0);
    flat.segments = 4;
    flat.length = 0.2;
    let mut curled = flat;
    curled.curl = 1.0;
    let flat = straight_hair(flat).ribbons();
    let curled = straight_hair(curled).ribbons();
    assert_eq!(flat.positions.len(), curled.positions.len());
    assert!(
        flat.positions
            .iter()
            .zip(&curled.positions)
            .any(|(a, b)| Vec3::from_array(*a).distance(Vec3::from_array(*b)) > 1e-4),
        "curl did not move the strip"
    );
    // The root and tip stay on the guide; the quarter point moves most.
    assert!(
        Vec3::from_array(flat.positions[0]).distance(Vec3::from_array(curled.positions[0])) < 1e-5
    );
    assert!(
        Vec3::from_array(flat.positions[8]).distance(Vec3::from_array(curled.positions[8])) < 1e-5
    );
}

#[test]
fn transformed_about_roots_scales_ribbon_curl_and_width() {
    let mut curled = settings(1, 0);
    curled.segments = 4;
    curled.length = 0.2;
    curled.width = 0.01;
    curled.curl = 1.0;
    let hair = straight_hair(curled);
    let full = hair.ribbons();
    let scaled = hair
        .transformed_about_roots(Vec3::ZERO, Quat::IDENTITY, Vec3::splat(0.5))
        .ribbons();
    assert_eq!(full.positions.len(), scaled.positions.len());
    for (index, (a, b)) in full.positions.iter().zip(&scaled.positions).enumerate() {
        let expected = Vec3::from_array(*a) * 0.5;
        let got = Vec3::from_array(*b);
        assert!(
            expected.distance(got) < 1e-6,
            "ribbon vertex {index} scales about the root: expected {expected:?}, got {got:?}"
        );
    }
}

#[test]
fn ribbons_skip_a_guide_that_cannot_make_a_frame() {
    let mut hair = Hair::new(settings(1, 0));
    hair.guides_mut().push(Guide {
        points: vec![Vec3::ZERO],
        root_normal: Vec3::Y,
    });
    assert!(hair.ribbons().is_empty());
}

fn straight_guide(root: Vec3, length: f32, segments: usize) -> Guide {
    Guide {
        points: (0..=segments)
            .map(|i| root + Vec3::Y * (length * i as f32 / segments as f32))
            .collect(),
        root_normal: Vec3::Y,
    }
}

fn stroke(tool: StrokeTool) -> StrokeOptions {
    StrokeOptions {
        tool,
        radius: 1.0,
        strength: 1.0,
        falloff: Falloff::Constant,
        smooth: false,
        symmetry: [false; 3],
    }
}

#[test]
fn set_settings_scales_length_and_resamples_segments_with_fixed_roots() {
    let mut base = settings(4, 0);
    base.length = 0.4;
    base.segments = 4;
    let mut hair = Hair::new(base);
    hair.guides_mut().push(Guide {
        points: vec![
            Vec3::ZERO,
            Vec3::new(0.0, 0.1, 0.0),
            Vec3::new(0.0, 0.15, 0.0),
            Vec3::new(0.0, 0.35, 0.0),
            Vec3::new(0.0, 0.4, 0.0),
        ],
        root_normal: Vec3::Y,
    });
    let root = hair.guides()[0].root();

    let mut next = base;
    next.length = 0.8;
    next.segments = 3;
    next.width = 0.012;
    next.curl = 0.5;
    next.seed = 17;
    next.color = [10, 20, 30];
    next.roughness = 0.25;
    hair.set_settings(next).expect("set settings");

    assert_eq!(*hair.settings(), next);
    assert_eq!(hair.guides()[0].root(), root, "the root stays fixed");
    let points = &hair.guides()[0].points;
    assert_eq!(points.len(), 4, "segments + 1 points");
    assert!((points[0].distance(root)).abs() < 1e-6);
    assert!(
        (points[3].y - 0.8).abs() < 1e-5,
        "length scaled from the root"
    );
    let spacing = points[1].distance(points[0]);
    for pair in points.windows(2) {
        assert!(
            (pair[0].distance(pair[1]) - spacing).abs() < 1e-5,
            "resampled points are evenly spaced"
        );
    }

    let before = hair.clone();
    for bad in [
        HairSettings {
            length: 0.0,
            ..next
        },
        HairSettings {
            segments: 1,
            ..next
        },
        HairSettings { width: 0.0, ..next },
        HairSettings {
            roughness: 2.0,
            ..next
        },
    ] {
        assert!(hair.set_settings(bad).is_err());
        assert_eq!(hair, before, "bad settings change nothing");
    }
}

#[test]
fn stroke_comb_moves_points_along_drag_and_keeps_roots_fixed() {
    let mut base = settings(1, 0);
    base.segments = 4;
    base.length = 0.2;
    let mut hair = straight_hair(base);
    let root = hair.guides()[0].root();
    let tip = hair.guides()[0].tip();
    let options = StrokeOptions {
        strength: 0.5,
        ..stroke(StrokeTool::Comb)
    };
    let touched = hair
        .stroke(
            &options,
            &[StrokeDab {
                point: tip,
                drag: Vec3::new(0.2, 0.0, 0.0),
                guide: 0,
            }],
        )
        .expect("comb");
    assert_eq!(touched, 1);
    let points = &hair.guides()[0].points;
    assert_eq!(points[0], root, "the root never moves");
    assert!((points[1].x - 0.025).abs() < 1e-5);
    assert!((points[2].x - 0.05).abs() < 1e-5);
    assert!(
        (points[4].x - 0.1).abs() < 1e-5,
        "the tip gets full strength"
    );
    for (i, point) in points.iter().enumerate().skip(1) {
        assert!((point.y - tip.y * i as f32 / 4.0).abs() < 1e-5);
    }
}

#[test]
fn stroke_smooth_reduces_a_bent_guide_without_moving_the_root() {
    let mut base = settings(1, 0);
    base.segments = 4;
    let zigzag = vec![
        Vec3::ZERO,
        Vec3::new(0.1, 0.05, 0.0),
        Vec3::new(-0.1, 0.1, 0.0),
        Vec3::new(0.1, 0.15, 0.0),
        Vec3::new(0.0, 0.2, 0.0),
    ];
    let mut plain = Hair::new(base);
    plain.guides_mut().push(Guide {
        points: zigzag.clone(),
        root_normal: Vec3::Y,
    });
    let mut smooth = plain.clone();
    let hit = Vec3::new(0.0, 0.1, 0.0);
    let dab = StrokeDab {
        point: hit,
        drag: Vec3::new(0.05, 0.0, 0.0),
        guide: 0,
    };
    let mut options = stroke(StrokeTool::Comb);
    options.strength = 0.5;
    plain.stroke(&options, &[dab]).expect("plain comb");
    let plain_points = plain.guides()[0].points.clone();
    options.smooth = true;
    smooth.stroke(&options, &[dab]).expect("smooth comb");
    assert_ne!(
        smooth.guides()[0].points,
        plain_points,
        "smoothing changes the moved guide"
    );
    assert_eq!(plain.guides()[0].root(), Vec3::ZERO, "the root stays fixed");
    assert_eq!(smooth.guides()[0].root(), Vec3::ZERO);
    assert!(smooth.guides()[0].points.iter().all(|p| p.is_finite()));
}

#[test]
fn stroke_clump_pulls_guide_points_toward_the_picked_tip() {
    let mut base = settings(2, 0);
    base.segments = 4;
    base.length = 0.2;
    let mut hair = Hair::new(base);
    hair.guides_mut().push(straight_guide(Vec3::ZERO, 0.2, 4));
    hair.guides_mut()
        .push(straight_guide(Vec3::new(0.2, 0.0, 0.0), 0.2, 4));
    let picked_tip = hair.guides()[0].tip();
    let root = hair.guides()[1].root();
    let options = StrokeOptions {
        radius: 0.02,
        ..stroke(StrokeTool::Clump)
    };
    let dab = StrokeDab {
        point: hair.guides()[1].tip(),
        drag: Vec3::ZERO,
        guide: 0,
    };
    let touched = hair.stroke(&options, &[dab]).expect("clump");
    assert_eq!(touched, 1);
    let guide = &hair.guides()[1];
    assert_eq!(guide.root(), root, "the root never moves");
    assert!(
        guide.tip().distance(picked_tip) < 1e-5,
        "the tip reaches the picked tip at full strength"
    );
    assert!(
        (guide.points[2].x - 0.2).abs() < 1e-6,
        "points outside the radius stay put"
    );
}

#[test]
fn stroke_trim_cuts_at_arc_length_and_keeps_segments_plus_one_points() {
    let mut base = settings(1, 0);
    base.segments = 4;
    base.length = 0.4;
    let mut hair = Hair::new(base);
    hair.guides_mut().push(Guide {
        points: vec![
            Vec3::ZERO,
            Vec3::new(0.0, 0.1, 0.0),
            Vec3::new(0.0, 0.2, 0.0),
            Vec3::new(0.2, 0.2, 0.0),
            Vec3::new(0.2, 0.4, 0.0),
        ],
        root_normal: Vec3::Y,
    });
    let options = StrokeOptions {
        radius: 0.06,
        ..stroke(StrokeTool::Trim)
    };
    let hit = Vec3::new(0.2, 0.15, 0.0);
    let dab = StrokeDab {
        point: hit,
        drag: Vec3::ZERO,
        guide: 0,
    };
    assert_eq!(hair.stroke(&options, &[dab]).expect("trim"), 1);
    let points = &hair.guides()[0].points;
    assert_eq!(points.len(), 5, "trim keeps segments + 1 points");
    assert_eq!(points[0], Vec3::ZERO, "the root never moves");
    assert!(points[4].distance(Vec3::new(0.2, 0.2, 0.0)) < 1e-5);
    for pair in points.windows(2) {
        assert!(
            (pair[0].distance(pair[1]) - 0.1).abs() < 1e-5,
            "the kept part is resampled evenly: {points:?}"
        );
    }
    assert_eq!(hair.triangle_count(), 8, "the triangle count stays fixed");

    // A cut inside the first segment is skipped.
    let before = hair.clone();
    let inside_first = StrokeDab {
        point: Vec3::new(0.0, 0.03, 0.0),
        drag: Vec3::ZERO,
        guide: 0,
    };
    assert_eq!(
        hair.stroke(&options, &[inside_first]).expect("trim skip"),
        0
    );
    assert_eq!(hair, before);
}

#[test]
fn stroke_symmetry_mirrors_the_hit_and_drag() {
    let mut base = settings(2, 0);
    base.segments = 4;
    base.length = 0.2;
    let mut hair = Hair::new(base);
    hair.guides_mut()
        .push(straight_guide(Vec3::new(0.2, 0.0, 0.0), 0.2, 4));
    hair.guides_mut()
        .push(straight_guide(Vec3::new(-0.2, 0.0, 0.0), 0.2, 4));
    let options = StrokeOptions {
        radius: 0.02,
        symmetry: [true, false, false],
        ..stroke(StrokeTool::Comb)
    };
    let dab = StrokeDab {
        point: hair.guides()[0].tip(),
        drag: Vec3::new(0.05, 0.1, 0.0),
        guide: 0,
    };
    hair.stroke(&options, &[dab]).expect("symmetric comb");
    let right = hair.guides()[0].tip();
    let left = hair.guides()[1].tip();
    assert!((right.x - 0.25).abs() < 1e-5);
    assert!((right.y - 0.3).abs() < 1e-5);
    assert!((left.x + 0.25).abs() < 1e-5, "X mirrors across the origin");
    assert!((left.y - 0.3).abs() < 1e-5);
    assert_eq!(hair.guides()[0].root(), Vec3::new(0.2, 0.0, 0.0));
    assert_eq!(hair.guides()[1].root(), Vec3::new(-0.2, 0.0, 0.0));
}

#[test]
fn stroke_validates_tools_dabs_and_options_without_a_change() {
    for (name, tool) in [
        ("comb", StrokeTool::Comb),
        ("clump", StrokeTool::Clump),
        ("trim", StrokeTool::Trim),
    ] {
        assert_eq!(StrokeTool::from_name(name), Some(tool));
        assert_eq!(tool.name(), name);
    }
    assert!(StrokeTool::from_name("cut").is_none());
    for (name, falloff) in [
        ("smooth", Falloff::Smooth),
        ("sphere", Falloff::Sphere),
        ("sharp", Falloff::Sharp),
        ("linear", Falloff::Linear),
        ("constant", Falloff::Constant),
    ] {
        assert_eq!(Falloff::from_name(name), Some(falloff));
        assert_eq!(falloff.name(), name);
        assert!((falloff.weight(0.0) - 1.0).abs() < 1e-6);
        assert_eq!(falloff.weight(1.5), 0.0);
    }
    assert!(Falloff::from_name("flat").is_none());
    assert!(Falloff::Sharp.weight(0.25) < Falloff::Linear.weight(0.25));
    assert!(Falloff::Smooth.weight(0.25) > Falloff::Linear.weight(0.25));

    let mut empty = Hair::new(settings(1, 0));
    let dab = StrokeDab {
        point: Vec3::ZERO,
        drag: Vec3::X,
        guide: 0,
    };
    assert!(empty.stroke(&stroke(StrokeTool::Comb), &[dab]).is_err());

    let mut base = settings(1, 0);
    base.segments = 4;
    let mut hair = straight_hair(base);
    let before = hair.clone();
    let tip = hair.guides()[0].tip();
    let good = StrokeDab {
        point: tip,
        drag: Vec3::X * 0.01,
        guide: 0,
    };
    assert!(hair.stroke(&stroke(StrokeTool::Comb), &[]).is_err());
    let mut options = stroke(StrokeTool::Comb);
    options.radius = 0.001;
    assert!(hair.stroke(&options, &[good]).is_err());
    options.radius = 1.1;
    assert!(hair.stroke(&options, &[good]).is_err());
    options.radius = 0.08;
    options.strength = -0.1;
    assert!(hair.stroke(&options, &[good]).is_err());
    options.strength = 1.1;
    assert!(hair.stroke(&options, &[good]).is_err());
    options.strength = 0.5;
    let bad_guide = StrokeDab { guide: 9, ..good };
    assert!(hair.stroke(&options, &[bad_guide]).is_err());
    let not_a_number = StrokeDab {
        point: Vec3::new(f32::NAN, 0.0, 0.0),
        ..good
    };
    assert!(hair.stroke(&options, &[not_a_number]).is_err());
    assert_eq!(hair, before, "a refused stroke changes nothing");
}

#[test]
fn transform_translates_rotates_and_scales_points_and_normals() {
    let mut hair = Hair::new(settings(1, 0));
    let normal = Vec3::new(0.6, 0.8, 0.0);
    let points = vec![
        Vec3::new(1.0, 0.5, -0.25),
        Vec3::new(1.1, 0.9, -0.25),
        Vec3::new(1.2, 1.3, -0.25),
    ];
    hair.guides_mut().push(Guide {
        points: points.clone(),
        root_normal: normal,
    });
    let saved = *hair.settings();

    let offset = Vec3::new(0.5, -0.25, 0.75);
    hair.transform(Vec3::ZERO, offset, Quat::IDENTITY, Vec3::ONE);
    let guide = &hair.guides()[0];
    for (before, after) in points.iter().zip(&guide.points) {
        assert!(after.distance(*before + offset) < 1e-5, "translate");
    }
    assert!(
        guide.root_normal.distance(normal) < 1e-5,
        "translate keeps the normal"
    );

    // Translation must not normalize a loaded custom normal it did not turn.
    let mut custom = Hair::new(settings(1, 0));
    let custom_normal = normal * 2.0;
    custom.guides_mut().push(Guide {
        points: points.clone(),
        root_normal: custom_normal,
    });
    custom.transform(Vec3::ZERO, offset, Quat::IDENTITY, Vec3::ONE);
    assert_eq!(custom.guides()[0].root_normal, custom_normal);

    let scale = 2.0;
    hair.transform(Vec3::ZERO, Vec3::ZERO, Quat::IDENTITY, Vec3::splat(scale));
    let guide = &hair.guides()[0];
    for (before, after) in points.iter().zip(&guide.points) {
        assert!(after.distance((*before + offset) * scale) < 1e-5, "scale");
    }
    assert!(
        guide.root_normal.distance(normal) < 1e-5,
        "uniform scale keeps the normal"
    );

    let pivot = Vec3::new(0.25, -0.5, 0.75);
    let rotation = Quat::from_rotation_z(std::f32::consts::FRAC_PI_2);
    hair.transform(pivot, Vec3::ZERO, rotation, Vec3::ONE);
    let guide = &hair.guides()[0];
    for (before, after) in points.iter().zip(&guide.points) {
        let world = (*before + offset) * scale;
        let expected = pivot + rotation * (world - pivot);
        assert!(after.distance(expected) < 1e-5, "rotate about the pivot");
    }
    let expected_normal = rotation * normal;
    assert!(
        guide.root_normal.distance(expected_normal) < 1e-5,
        "rotate the normal"
    );
    assert_eq!(*hair.settings(), saved, "transform keeps the settings");

    // Combined non-uniform scale, rotation and offset: points follow the same
    // order as the mesh, and normals use the inverse transpose.
    let mut guide_hair = Hair::new(settings(1, 0));
    let diagonal = Vec3::new(1.0, 1.0, 1.0).normalize();
    let guide_points = vec![Vec3::ZERO, diagonal * 0.2, diagonal * 0.4];
    guide_hair.guides_mut().push(Guide {
        points: guide_points.clone(),
        root_normal: diagonal,
    });
    let pivot = Vec3::new(0.1, -0.2, 0.3);
    let rotation = Quat::from_rotation_y(0.3);
    let scale = Vec3::new(2.0, 1.0, 0.5);
    let offset = Vec3::new(-0.1, 0.4, 0.2);
    guide_hair.transform(pivot, offset, rotation, scale);
    let guide = &guide_hair.guides()[0];
    for (before, after) in guide_points.iter().zip(&guide.points) {
        let expected = pivot + (rotation * (*before - pivot)) * scale + offset;
        assert!(after.distance(expected) < 1e-5, "combined point transform");
    }
    let rotated = rotation * diagonal;
    let inverse = Vec3::new(
        rotated.x / scale.x,
        rotated.y / scale.y,
        rotated.z / scale.z,
    );
    let expected_normal = inverse.normalize();
    assert!(
        guide.root_normal.distance(expected_normal) < 1e-5,
        "non-uniform scale uses the inverse transpose"
    );
    assert!((guide.root_normal.length() - 1.0).abs() < 1e-5);
    let tangent = Vec3::new(1.0, -1.0, 0.0).normalize();
    let scaled_tangent = ((rotation * tangent) * scale).normalize();
    assert!(
        guide.root_normal.dot(scaled_tangent).abs() < 1e-5,
        "the transformed normal stays perpendicular to the scaled surface"
    );
}

#[test]
fn stiffness_droops_new_guides_and_models_change_ribbon_widths() {
    let mesh = cube();
    let top = (0..mesh.face_count())
        .map(|index| FaceId::new(index as u32))
        .find(|face| mesh.face_normal(*face).dot(Vec3::Y) > 0.9)
        .expect("top face");
    let selection = Selection::faces([top]);

    let base = HairSettings {
        count: 4,
        segments: 4,
        length: 0.4,
        seed: 3,
        ..HairSettings::default()
    };
    let mut stiff = Hair::new(HairSettings {
        stiffness: 1.0,
        ..base
    });
    stiff.grow(&mesh, &selection).expect("stiff grow");
    let mut soft = Hair::new(HairSettings {
        stiffness: 0.0,
        ..base
    });
    soft.grow(&mesh, &selection).expect("soft grow");
    for (stiff_guide, soft_guide) in stiff.guides().iter().zip(soft.guides()) {
        let stiff_tip = stiff_guide.tip();
        let soft_tip = soft_guide.tip();
        assert!(
            soft_tip.y < stiff_tip.y - 0.05,
            "a soft strand droops down: {} vs {}",
            soft_tip.y,
            stiff_tip.y
        );
        let sideways = Vec3::new(soft_tip.x - stiff_tip.x, 0.0, soft_tip.z - stiff_tip.z);
        assert!(
            sideways.length() > 0.05,
            "a soft strand bends sideways: {sideways:?}"
        );
        assert_eq!(
            stiff_guide.root(),
            soft_guide.root(),
            "stiffness changes the curve, not the root"
        );
    }
    assert!(stiff.ribbon_problem().is_none());
    assert!(soft.ribbon_problem().is_none());

    let widths = |model: HairModel| -> (f32, f32, f32) {
        let mut hair = Hair::new(HairSettings {
            count: 1,
            model,
            ..base
        });
        hair.grow(&mesh, &selection).expect("model grow");
        assert!(hair.ribbon_problem().is_none(), "{model:?} ribbons ok");
        let tri = hair.ribbons();
        let width = |point: usize| {
            let a = Vec3::from_array(tri.positions[point * 2]);
            let b = Vec3::from_array(tri.positions[point * 2 + 1]);
            a.distance(b)
        };
        (width(0), width(2), width(base.segments))
    };
    let strands = widths(HairModel::Strands);
    let patches = widths(HairModel::Patches);
    let fur = widths(HairModel::Fur);
    let leaves = widths(HairModel::Leaves);
    let feathers = widths(HairModel::Feathers);
    assert!(patches.0 > strands.0 * 2.0, "patches are broad at the root");
    assert!(
        fur.0 > strands.0 * 1.2,
        "fur is fuller at the root than strands"
    );
    assert!(fur.0 < patches.0, "fur is narrower than patches");
    assert!(
        fur.1 > strands.1 * 1.5,
        "fur keeps its body toward the middle"
    );
    assert!(
        fur.2 < fur.0 * 0.25,
        "fur tapers to a soft point: root {} tip {}",
        fur.0,
        fur.2
    );
    assert!(fur.2 > 0.0, "fur keeps a non-zero tip");
    assert!(leaves.1 > strands.1 * 2.0, "leaves widen toward the middle");
    assert!(leaves.0 < strands.0, "a leaf starts narrow at its stem");
    assert!(
        feathers.0 > strands.0 * 1.5,
        "feathers are wider at the root"
    );
    assert_eq!(HairModel::from_name("fur"), Some(HairModel::Fur));
    assert_eq!(HairModel::from_name("furs"), Some(HairModel::Fur));
    assert_eq!(HairModel::Fur.name(), "fur");
    assert_eq!(HairModel::Fur.label(), "Fur");
    assert!(HairModel::ALL.contains(&HairModel::Fur));
}
