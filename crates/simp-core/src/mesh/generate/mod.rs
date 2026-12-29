//! Deterministic low-poly and high-poly procedural generators.
//!
//! Every generator builds a closed, outward-facing mesh from simple closed
//! parts. The same kind, seed, size and [`PolyCount`] always give the same
//! mesh. Results sit on the ground (lowest point at y = 0) and are checked
//! before they return. Generator categories live in modules under this
//! directory; `builder.rs` holds the shared polygon accumulator, and this
//! module holds the random stream, dispatch and public API.

use glam::Vec3;

use super::Mesh;
use crate::check;
use crate::hair::Hair;

mod builder;
mod buildings;
mod creatures;
mod everyday;
mod fungi;
mod fur;
mod interior;
mod office;
mod paint;
mod plants;
mod platforms;
mod rocks;
mod sea_life;
#[cfg(test)]
mod tests;
mod tools;
mod trees;

use builder::Builder;
use buildings::{barn, cabin, house, shed, shop, tower};
use creatures::{
    bear, biped, biped_alien, biped_man, biped_sasquatch, biped_woman, bird, capybara, cat, dog,
    fox, insect, koala, quadruped, snake, spider,
};
use everyday::{backpack, book, bucket, clock, lamp, mug, plate, umbrella};
use fungi::mushroom;
use fur::{fur_hair, fur_style};
use interior::{bed, carpet, door, fireplace, kitchen_counter, sofa, stairs, wall_lamp, window};
use office::{bookshelf, computer, desk, desk_lamp, filing_cabinet, office_chair, printer};
use plants::{fern, plant};
use platforms::{
    bridge_platform, floating_platform, platform, ramp_platform, round_platform, stepped_platform,
};
use rocks::{boulder, crystal_cluster, gem, geode, ore_cluster, rock};
use sea_life::{coral, fish, octopus, shell, spiral_shell, squid};
use tools::{axe, hammer, pickaxe, saw, screwdriver, shovel, wrench};
use trees::{leafy_tree, leafy_tree_hair, pine, tree};

pub use paint::{
    GENERATOR_COLOR_COUNT, GeneratorColorSpec, GeneratorPaintSpec, GeneratorPattern, paint_spec,
};

/// Every generator kind, in command order.
pub const KINDS: &[&str] = &[
    "plant",
    "fern",
    "bushy_tree",
    "leafy_tree",
    "pine",
    "mushroom",
    "coral",
    "shell",
    "spiral_shell",
    "biped",
    "biped_man",
    "biped_woman",
    "biped_sasquatch",
    "biped_alien",
    "quadruped",
    "dog",
    "cat",
    "bear",
    "fox",
    "koala",
    "capybara",
    "fish",
    "snake",
    "octopus",
    "squid",
    "spider",
    "insect",
    "bird",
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
];

/// Polygon budget of a procedural build: low-poly for game-ready shapes,
/// high-poly for close-ups and baking.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PolyCount {
    /// The default low-poly budget.
    #[default]
    Low,
    /// Twice the tube sides, one more ellipsoid subdivision and twice the
    /// shell ribs of [`PolyCount::Low`].
    High,
}

impl PolyCount {
    /// Read `low` or `high` from a command parameter, ignoring case.
    pub fn from_name(name: &str) -> Option<Self> {
        match name.to_ascii_lowercase().as_str() {
            "low" => Some(Self::Low),
            "high" => Some(Self::High),
            _ => None,
        }
    }

    /// The command parameter name.
    pub fn name(self) -> &'static str {
        match self {
            Self::Low => "low",
            Self::High => "high",
        }
    }
}

/// A generated mesh plus any procedural hair that belongs to it (leaf foliage
/// for `leafy_tree`, or a Fur coat for furry creatures and `carpet`).
#[derive(Clone, Debug, PartialEq)]
pub struct GeneratedAsset {
    pub mesh: Mesh,
    pub hair: Option<Hair>,
}

/// Build one deterministic low-poly mesh.
pub fn generate(kind: &str, seed: u32, size: f32) -> Result<Mesh, String> {
    generate_with_poly(kind, seed, size, PolyCount::Low)
}

/// Build one deterministic mesh with the given polygon budget.
pub fn generate_with_poly(
    kind: &str,
    seed: u32,
    size: f32,
    poly: PolyCount,
) -> Result<Mesh, String> {
    generate_asset(kind, seed, size, poly).map(|asset| asset.mesh)
}

/// Build one deterministic mesh and its optional procedural hair. `tree` is
/// an alias for `bushy_tree`; `leafy_tree` builds a bare trunk and branches and
/// grows its leaves on the branch ends with the Hair `Leaves` model. Furry
/// animals (`quadruped`, `dog`, `cat`, `bear`, `fox`, `koala`, `capybara`,
/// `biped`, `biped_sasquatch`) and `carpet` grow a `Fur` hair layer.
pub fn generate_asset(
    kind: &str,
    seed: u32,
    size: f32,
    poly: PolyCount,
) -> Result<GeneratedAsset, String> {
    if !size.is_finite() {
        return Err("size must be a finite number".into());
    }
    let size = size.clamp(0.05, 100.0);
    let canonical = match kind {
        "tree" | "bushy_tree" => "bushy_tree",
        other => other,
    };
    let mut rng = Rng::new(seed);
    let mut builder = Builder::new(poly);
    let mut leafy_tips = Vec::new();
    match canonical {
        "plant" => plant(&mut builder, &mut rng),
        "fern" => fern(&mut builder, &mut rng),
        "bushy_tree" => tree(&mut builder, &mut rng),
        "leafy_tree" => leafy_tips = leafy_tree(&mut builder, &mut rng),
        "pine" => pine(&mut builder, &mut rng),
        "mushroom" => mushroom(&mut builder, &mut rng),
        "coral" => coral(&mut builder, &mut rng),
        "shell" => shell(&mut builder, &mut rng),
        "spiral_shell" => spiral_shell(&mut builder, &mut rng),
        "biped" => biped(&mut builder, &mut rng),
        "biped_man" => biped_man(&mut builder, &mut rng),
        "biped_woman" => biped_woman(&mut builder, &mut rng),
        "biped_sasquatch" => biped_sasquatch(&mut builder, &mut rng),
        "biped_alien" => biped_alien(&mut builder, &mut rng),
        "quadruped" => quadruped(&mut builder, &mut rng),
        "dog" => dog(&mut builder, &mut rng),
        "cat" => cat(&mut builder, &mut rng),
        "bear" => bear(&mut builder, &mut rng),
        "fox" => fox(&mut builder, &mut rng),
        "koala" => koala(&mut builder, &mut rng),
        "capybara" => capybara(&mut builder, &mut rng),
        "fish" => fish(&mut builder, &mut rng),
        "snake" => snake(&mut builder, &mut rng),
        "octopus" => octopus(&mut builder, &mut rng),
        "squid" => squid(&mut builder, &mut rng),
        "spider" => spider(&mut builder, &mut rng),
        "insect" => insect(&mut builder, &mut rng),
        "bird" => bird(&mut builder, &mut rng),
        "platform" => platform(&mut builder, &mut rng),
        "stepped_platform" => stepped_platform(&mut builder, &mut rng),
        "ramp_platform" => ramp_platform(&mut builder, &mut rng),
        "round_platform" => round_platform(&mut builder, &mut rng),
        "floating_platform" => floating_platform(&mut builder, &mut rng),
        "bridge_platform" => bridge_platform(&mut builder, &mut rng),
        "rock" => rock(&mut builder, &mut rng),
        "boulder" => boulder(&mut builder, &mut rng),
        "crystal_cluster" => crystal_cluster(&mut builder, &mut rng),
        "gem" => gem(&mut builder, &mut rng),
        "geode" => geode(&mut builder, &mut rng),
        "ore_cluster" => ore_cluster(&mut builder, &mut rng),
        "hammer" => hammer(&mut builder, &mut rng),
        "wrench" => wrench(&mut builder, &mut rng),
        "screwdriver" => screwdriver(&mut builder, &mut rng),
        "saw" => saw(&mut builder, &mut rng),
        "axe" => axe(&mut builder, &mut rng),
        "shovel" => shovel(&mut builder, &mut rng),
        "pickaxe" => pickaxe(&mut builder, &mut rng),
        "house" => house(&mut builder, &mut rng),
        "cabin" => cabin(&mut builder, &mut rng),
        "shed" => shed(&mut builder, &mut rng),
        "tower" => tower(&mut builder, &mut rng),
        "shop" => shop(&mut builder, &mut rng),
        "barn" => barn(&mut builder, &mut rng),
        "desk" => desk(&mut builder, &mut rng),
        "office_chair" => office_chair(&mut builder, &mut rng),
        "filing_cabinet" => filing_cabinet(&mut builder, &mut rng),
        "computer" => computer(&mut builder, &mut rng),
        "printer" => printer(&mut builder, &mut rng),
        "bookshelf" => bookshelf(&mut builder, &mut rng),
        "desk_lamp" => desk_lamp(&mut builder, &mut rng),
        "door" => door(&mut builder, &mut rng),
        "window" => window(&mut builder, &mut rng),
        "stairs" => stairs(&mut builder, &mut rng),
        "fireplace" => fireplace(&mut builder, &mut rng),
        "kitchen_counter" => kitchen_counter(&mut builder, &mut rng),
        "bed" => bed(&mut builder, &mut rng),
        "sofa" => sofa(&mut builder, &mut rng),
        "carpet" => carpet(&mut builder, &mut rng),
        "wall_lamp" => wall_lamp(&mut builder, &mut rng),
        "mug" => mug(&mut builder, &mut rng),
        "plate" => plate(&mut builder, &mut rng),
        "book" => book(&mut builder, &mut rng),
        "lamp" => lamp(&mut builder, &mut rng),
        "clock" => clock(&mut builder, &mut rng),
        "bucket" => bucket(&mut builder, &mut rng),
        "backpack" => backpack(&mut builder, &mut rng),
        "umbrella" => umbrella(&mut builder, &mut rng),
        _ => return Err(format!("unknown generator kind: {kind}")),
    }
    let min_y = builder.min_y();
    let bare_spots: Vec<(Vec3, f32)> = builder
        .bare_spots
        .iter()
        .map(|(center, radius)| {
            (
                Vec3::new(center.x * size, (center.y - min_y) * size, center.z * size),
                radius * size,
            )
        })
        .collect();
    let mesh = builder.finish(size)?;
    let hair = if canonical == "leafy_tree" {
        let tips: Vec<Vec3> = leafy_tips
            .iter()
            .map(|p| Vec3::new(p.x * size, (p.y - min_y) * size, p.z * size))
            .collect();
        Some(leafy_tree_hair(&mesh, &tips, seed, size)?)
    } else if let Some(style) = fur_style(canonical) {
        Some(fur_hair(&mesh, &style, &bare_spots, seed, size)?)
    } else {
        None
    };
    let no_hair = Hair::default();
    let report = check::check(&mesh, hair.as_ref().unwrap_or(&no_hair));
    if !report.ok {
        return Err(format!(
            "generated {kind} failed check: {}",
            report.problems.join("; ")
        ));
    }
    Ok(GeneratedAsset { mesh, hair })
}

/// Small deterministic xorshift64 generator. Each u32 seed maps to a
/// distinct nonzero 64-bit state, so different seeds never share a stream.
struct Rng(u64);

impl Rng {
    fn new(seed: u32) -> Self {
        Self(0x9e37_79b9_7f4a_7c15 ^ u64::from(seed))
    }

    fn next_u32(&mut self) -> u32 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        (x.wrapping_mul(0x2545_f491_4f6c_dd1d) >> 32) as u32
    }

    fn unit(&mut self) -> f32 {
        (self.next_u32() >> 8) as f32 / 16_777_216.0
    }

    fn range(&mut self, low: f32, high: f32) -> f32 {
        low + (high - low) * self.unit()
    }
}

fn trunk_point_at_height(points: &[Vec3], y: f32) -> Vec3 {
    for pair in points.windows(2) {
        if y >= pair[0].y && y <= pair[1].y {
            let span = pair[1].y - pair[0].y;
            let t = if span > 1e-6 {
                ((y - pair[0].y) / span).clamp(0.0, 1.0)
            } else {
                0.0
            };
            return pair[0].lerp(pair[1], t);
        }
    }
    points.last().copied().unwrap_or(Vec3::ZERO)
}
