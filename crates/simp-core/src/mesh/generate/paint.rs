//! Paint recipes for procedural generators.
//!
//! Each generator kind has three labelled base colours with recommended
//! defaults and a short list of patterns that fit the shape. The same recipe
//! feeds the Generator panel, `mesh.generate` and the paint application code.

use glam::Vec3;

/// Number of labelled colours in every generator paint recipe.
pub const GENERATOR_COLOR_COUNT: usize = 3;

/// Pattern used to vary the primary colour over a generated shape.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GeneratorPattern {
    Solid,
    Stripes,
    Spots,
    Checker,
    Scales,
    Waves,
    Chevrons,
}

impl GeneratorPattern {
    /// Every pattern, in documentation order.
    pub const ALL: [Self; 7] = [
        Self::Solid,
        Self::Stripes,
        Self::Spots,
        Self::Checker,
        Self::Scales,
        Self::Waves,
        Self::Chevrons,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Solid => "solid",
            Self::Stripes => "stripes",
            Self::Spots => "spots",
            Self::Checker => "checker",
            Self::Scales => "scales",
            Self::Waves => "waves",
            Self::Chevrons => "chevrons",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Solid => "Solid",
            Self::Stripes => "Stripes",
            Self::Spots => "Spots",
            Self::Checker => "Checker",
            Self::Scales => "Scales",
            Self::Waves => "Waves",
            Self::Chevrons => "Chevrons",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        match name.to_ascii_lowercase().as_str() {
            "solid" => Some(Self::Solid),
            "stripes" | "bands" => Some(Self::Stripes),
            "spots" => Some(Self::Spots),
            "checker" | "checks" | "checkers" => Some(Self::Checker),
            "scales" | "shingles" => Some(Self::Scales),
            "waves" | "wave" => Some(Self::Waves),
            "chevrons" | "chevron" => Some(Self::Chevrons),
            _ => None,
        }
    }
}

/// One labelled colour setting in a generator recipe.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GeneratorColorSpec {
    pub key: &'static str,
    pub label: &'static str,
    pub default_rgb: [u8; 3],
}

/// Which face colours the base recipe paints before a pattern is added.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PaintStyle {
    /// Primary foliage, secondary stem or trunk, accent top tips or fruit.
    Foliage,
    /// Primary cap, secondary stem.
    Cap,
    /// Primary body, secondary underside.
    Creature,
    /// Primary upper body, secondary lower body, accent head or skin.
    Biped,
    /// Primary sides, secondary upward faces, accent lower trim.
    HardSurface,
    /// Primary middle, secondary lower body, accent top.
    Banded,
}

/// Colours, default pattern and pattern list for one generator kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GeneratorPaintSpec {
    pub colors: [GeneratorColorSpec; GENERATOR_COLOR_COUNT],
    pub patterns: &'static [GeneratorPattern],
    style: PaintStyle,
}

impl GeneratorPaintSpec {
    /// Recommended colour defaults in recipe order.
    pub fn default_colors(&self) -> [[u8; 3]; GENERATOR_COLOR_COUNT] {
        std::array::from_fn(|index| self.colors[index].default_rgb)
    }

    /// Recommended pattern, the first pattern in the list.
    pub fn default_pattern(&self) -> GeneratorPattern {
        self.patterns[0]
    }

    /// True when `pattern` is offered by this generator.
    pub fn has_pattern(&self, pattern: GeneratorPattern) -> bool {
        self.patterns.contains(&pattern)
    }

    /// Base colour index for one face: 0 primary, 1 secondary, 2 accent.
    pub(crate) fn face_base(&self, centroid: Vec3, normal: Vec3, min: Vec3, size: Vec3) -> u8 {
        let yf = ((centroid.y - min.y) / size.y).clamp(0.0, 1.0);
        match self.style {
            PaintStyle::Foliage => {
                if yf < 0.42 {
                    1
                } else if yf > 0.90 {
                    2
                } else {
                    0
                }
            }
            PaintStyle::Cap => {
                if yf > 0.48 {
                    0
                } else {
                    1
                }
            }
            PaintStyle::Creature => {
                if normal.y < -0.15 {
                    1
                } else {
                    0
                }
            }
            PaintStyle::Biped => {
                if yf < 0.48 {
                    1
                } else if yf > 0.90 {
                    2
                } else {
                    0
                }
            }
            PaintStyle::HardSurface => {
                if normal.y > 0.55 {
                    1
                } else if yf < 0.08 {
                    2
                } else {
                    0
                }
            }
            PaintStyle::Banded => {
                if yf < 0.35 {
                    1
                } else if yf > 0.90 {
                    2
                } else {
                    0
                }
            }
        }
    }
}

const fn color(key: &'static str, label: &'static str, rgb: [u8; 3]) -> GeneratorColorSpec {
    GeneratorColorSpec {
        key,
        label,
        default_rgb: rgb,
    }
}

const SOLID: &[GeneratorPattern] = &[GeneratorPattern::Solid];
const SOLID_STRIPES: &[GeneratorPattern] = &[GeneratorPattern::Solid, GeneratorPattern::Stripes];
const SOLID_SPOTS_STRIPES: &[GeneratorPattern] = &[
    GeneratorPattern::Solid,
    GeneratorPattern::Spots,
    GeneratorPattern::Stripes,
];
const SOLID_STRIPES_SPOTS: &[GeneratorPattern] = &[
    GeneratorPattern::Solid,
    GeneratorPattern::Stripes,
    GeneratorPattern::Spots,
];
const SPOTS_SOLID_STRIPES: &[GeneratorPattern] = &[
    GeneratorPattern::Spots,
    GeneratorPattern::Solid,
    GeneratorPattern::Stripes,
];
const SPOTS_STRIPES_SOLID: &[GeneratorPattern] = &[
    GeneratorPattern::Spots,
    GeneratorPattern::Stripes,
    GeneratorPattern::Solid,
];
const STRIPES_SPOTS_SOLID: &[GeneratorPattern] = &[
    GeneratorPattern::Stripes,
    GeneratorPattern::Spots,
    GeneratorPattern::Solid,
];
const SOLID_STRIPES_CHECKER: &[GeneratorPattern] = &[
    GeneratorPattern::Solid,
    GeneratorPattern::Stripes,
    GeneratorPattern::Checker,
];
const SOLID_STRIPES_SCALES: &[GeneratorPattern] = &[
    GeneratorPattern::Solid,
    GeneratorPattern::Stripes,
    GeneratorPattern::Scales,
];
const SOLID_STRIPES_CHEVRONS_CHECKER: &[GeneratorPattern] = &[
    GeneratorPattern::Solid,
    GeneratorPattern::Stripes,
    GeneratorPattern::Chevrons,
    GeneratorPattern::Checker,
];
const SOLID_STRIPES_CHECKER_SPOTS: &[GeneratorPattern] = &[
    GeneratorPattern::Solid,
    GeneratorPattern::Stripes,
    GeneratorPattern::Checker,
    GeneratorPattern::Spots,
];
const STRIPES_SPOTS_SCALES_SOLID: &[GeneratorPattern] = &[
    GeneratorPattern::Stripes,
    GeneratorPattern::Spots,
    GeneratorPattern::Scales,
    GeneratorPattern::Solid,
];
const STRIPES_SCALES_WAVES_SPOTS_SOLID: &[GeneratorPattern] = &[
    GeneratorPattern::Stripes,
    GeneratorPattern::Scales,
    GeneratorPattern::Waves,
    GeneratorPattern::Spots,
    GeneratorPattern::Solid,
];
const STRIPES_SPOTS_WAVES_SCALES_SOLID: &[GeneratorPattern] = &[
    GeneratorPattern::Stripes,
    GeneratorPattern::Spots,
    GeneratorPattern::Waves,
    GeneratorPattern::Scales,
    GeneratorPattern::Solid,
];
const STRIPES_CHEVRONS_WAVES_CHECKER_SPOTS_SOLID: &[GeneratorPattern] = &[
    GeneratorPattern::Stripes,
    GeneratorPattern::Chevrons,
    GeneratorPattern::Waves,
    GeneratorPattern::Checker,
    GeneratorPattern::Spots,
    GeneratorPattern::Solid,
];
const STRIPES_WAVES_CHECKER_SPOTS_SOLID: &[GeneratorPattern] = &[
    GeneratorPattern::Stripes,
    GeneratorPattern::Waves,
    GeneratorPattern::Checker,
    GeneratorPattern::Spots,
    GeneratorPattern::Solid,
];

// Plants and trees.
const PLANT_COLORS: [GeneratorColorSpec; 3] = [
    color("leaves", "Leaves", [92, 156, 70]),
    color("stem", "Stem", [79, 107, 50]),
    color("blossom", "Blossom", [240, 192, 79]),
];
const FERN_COLORS: [GeneratorColorSpec; 3] = [
    color("fronds", "Fronds", [79, 145, 64]),
    color("stem", "Stem", [63, 106, 42]),
    color("tips", "Tips", [185, 214, 106]),
];
const TREE_COLORS: [GeneratorColorSpec; 3] = [
    color("leaves", "Leaves", [91, 150, 56]),
    color("trunk", "Trunk", [107, 74, 47]),
    color("fruit", "Fruit", [217, 107, 60]),
];
const LEAFY_TREE_COLORS: [GeneratorColorSpec; 3] = [
    color("leaves", "Leaves", [122, 182, 72]),
    color("trunk", "Trunk", [109, 80, 57]),
    color("fruit", "Fruit", [232, 194, 90]),
];
const PINE_COLORS: [GeneratorColorSpec; 3] = [
    color("needles", "Needles", [47, 115, 74]),
    color("trunk", "Trunk", [94, 64, 43]),
    color("cones", "Cones", [197, 138, 75]),
];

// Fungi and sea life.
const MUSHROOM_COLORS: [GeneratorColorSpec; 3] = [
    color("cap", "Cap", [182, 74, 50]),
    color("stem", "Stem", [232, 220, 195]),
    color("spots", "Spots", [255, 242, 216]),
];
const CORAL_COLORS: [GeneratorColorSpec; 3] = [
    color("body", "Body", [233, 108, 125]),
    color("tips", "Tips", [255, 209, 102]),
    color("polyps", "Polyps", [122, 82, 199]),
];
const SHELL_COLORS: [GeneratorColorSpec; 3] = [
    color("shell", "Shell", [232, 205, 176]),
    color("bands", "Bands", [183, 122, 85]),
    color("lip", "Lip", [255, 240, 223]),
];
const FISH_COLORS: [GeneratorColorSpec; 3] = [
    color("body", "Body", [76, 159, 216]),
    color("fins", "Fins", [255, 209, 102]),
    color("stripes", "Stripes", [232, 93, 90]),
];
const OCTOPUS_COLORS: [GeneratorColorSpec; 3] = [
    color("body", "Body", [155, 93, 229]),
    color("underside", "Belly", [241, 192, 232]),
    color("spots", "Spots", [255, 209, 102]),
];
const SQUID_COLORS: [GeneratorColorSpec; 3] = [
    color("body", "Body", [214, 104, 132]),
    color("fins", "Fins", [255, 205, 168]),
    color("spots", "Spots", [105, 78, 168]),
];

// Creatures and people.
const BIPED_COLORS: [GeneratorColorSpec; 3] = [
    color("shirt", "Shirt", [76, 118, 165]),
    color("trousers", "Trousers", [61, 67, 80]),
    color("skin", "Skin", [217, 167, 124]),
];
const BIPED_WOMAN_COLORS: [GeneratorColorSpec; 3] = [
    color("top", "Top", [180, 86, 124]),
    color("skirt", "Skirt", [51, 49, 61]),
    color("skin", "Skin", [224, 176, 141]),
];
const SASQUATCH_COLORS: [GeneratorColorSpec; 3] = [
    color("fur", "Fur", [106, 75, 54]),
    color("shins", "Shins", [79, 55, 40]),
    color("face", "Face", [216, 181, 147]),
];
const ALIEN_COLORS: [GeneratorColorSpec; 3] = [
    color("skin", "Skin", [125, 187, 106]),
    color("belly", "Belly", [211, 239, 189]),
    color("spots", "Spots", [90, 63, 154]),
];
const QUADRUPED_COLORS: [GeneratorColorSpec; 3] = [
    color("coat", "Coat", [183, 136, 92]),
    color("belly", "Belly", [234, 217, 193]),
    color("markings", "Markings", [91, 61, 41]),
];
const DOG_COLORS: [GeneratorColorSpec; 3] = [
    color("coat", "Coat", [173, 122, 77]),
    color("belly", "Belly", [239, 224, 203]),
    color("patch", "Patch", [93, 63, 40]),
];
const CAT_COLORS: [GeneratorColorSpec; 3] = [
    color("coat", "Coat", [217, 161, 94]),
    color("belly", "Belly", [255, 240, 217]),
    color("stripes", "Stripes", [93, 69, 49]),
];
const BEAR_COLORS: [GeneratorColorSpec; 3] = [
    color("fur", "Fur", [128, 91, 61]),
    color("muzzle", "Muzzle", [216, 190, 160]),
    color("belly", "Belly", [92, 63, 43]),
];
const FOX_COLORS: [GeneratorColorSpec; 3] = [
    color("coat", "Coat", [217, 111, 50]),
    color("chest", "Chest", [245, 230, 211]),
    color("socks", "Socks", [61, 48, 41]),
];
const KOALA_COLORS: [GeneratorColorSpec; 3] = [
    color("fur", "Fur", [154, 163, 171]),
    color("belly", "Belly", [232, 228, 220]),
    color("ears", "Ears", [215, 185, 164]),
];
const CAPYBARA_COLORS: [GeneratorColorSpec; 3] = [
    color("fur", "Fur", [154, 114, 72]),
    color("belly", "Belly", [217, 196, 162]),
    color("muzzle", "Muzzle", [93, 70, 50]),
];
const SNAKE_COLORS: [GeneratorColorSpec; 3] = [
    color("scales", "Scales", [108, 156, 76]),
    color("belly", "Belly", [232, 211, 158]),
    color("bands", "Bands", [212, 181, 60]),
];
const SPIDER_COLORS: [GeneratorColorSpec; 3] = [
    color("body", "Body", [62, 53, 66]),
    color("legs", "Legs", [38, 32, 41]),
    color("markings", "Markings", [223, 91, 80]),
];
const INSECT_COLORS: [GeneratorColorSpec; 3] = [
    color("body", "Body", [223, 162, 53]),
    color("wings", "Wings", [90, 70, 49]),
    color("spots", "Spots", [131, 201, 107]),
];
const BIRD_COLORS: [GeneratorColorSpec; 3] = [
    color("feathers", "Feathers", [77, 134, 196]),
    color("belly", "Belly", [238, 242, 247]),
    color("beak", "Beak", [240, 162, 58]),
];

// Hard-surface groups.
const PLATFORM_COLORS: [GeneratorColorSpec; 3] = [
    color("top", "Top", [141, 151, 168]),
    color("frame", "Frame", [93, 100, 114]),
    color("trim", "Trim", [240, 182, 75]),
];
const ROCK_COLORS: [GeneratorColorSpec; 3] = [
    color("stone", "Stone", [140, 145, 152]),
    color("creases", "Creases", [98, 103, 110]),
    color("veins", "Veins", [214, 179, 107]),
];
const CRYSTAL_COLORS: [GeneratorColorSpec; 3] = [
    color("crystal", "Crystal", [127, 215, 234]),
    color("base", "Base", [108, 87, 102]),
    color("glow", "Glow", [255, 242, 168]),
];
const TOOL_COLORS: [GeneratorColorSpec; 3] = [
    color("head", "Head", [154, 163, 173]),
    color("handle", "Handle", [138, 90, 54]),
    color("grip", "Grip", [224, 176, 74]),
];
const BUILDING_COLORS: [GeneratorColorSpec; 3] = [
    color("walls", "Walls", [217, 200, 170]),
    color("roof", "Roof", [150, 80, 62]),
    color("trim", "Trim", [93, 70, 55]),
];
const OFFICE_WOOD_COLORS: [GeneratorColorSpec; 3] = [
    color("body", "Body", [181, 138, 94]),
    color("top", "Top", [138, 108, 78]),
    color("accent", "Accent", [69, 84, 104]),
];
const OFFICE_ELECTRONIC_COLORS: [GeneratorColorSpec; 3] = [
    color("body", "Body", [63, 70, 82]),
    color("screen", "Screen", [127, 195, 216]),
    color("buttons", "Buttons", [224, 183, 78]),
];
const INTERIOR_COLORS: [GeneratorColorSpec; 3] = [
    color("frame", "Frame", [183, 143, 107]),
    color("panel", "Panel", [230, 216, 196]),
    color("trim", "Trim", [90, 73, 61]),
];
const CARPET_COLORS: [GeneratorColorSpec; 3] = [
    color("carpet", "Carpet", [142, 82, 96]),
    color("border", "Border", [227, 196, 126]),
    color("pattern", "Pattern", [242, 228, 200]),
];
const EVERYDAY_COLORS: [GeneratorColorSpec; 3] = [
    color("body", "Body", [198, 122, 99]),
    color("top", "Top", [241, 228, 207]),
    color("trim", "Trim", [68, 84, 106]),
];
const BOOK_COLORS: [GeneratorColorSpec; 3] = [
    color("cover", "Cover", [63, 108, 143]),
    color("pages", "Pages", [240, 231, 210]),
    color("spine", "Spine", [217, 164, 65]),
];
const UMBRELLA_COLORS: [GeneratorColorSpec; 3] = [
    color("canopy", "Canopy", [217, 95, 82]),
    color("handle", "Handle", [74, 58, 50]),
    color("tips", "Tips", [244, 211, 94]),
];
const FALLBACK_COLORS: [GeneratorColorSpec; 3] = [
    color("primary", "Primary", [78, 127, 176]),
    color("secondary", "Secondary", [242, 193, 78]),
    color("accent", "Accent", [217, 83, 79]),
];

/// Paint recipe for `kind`. `tree` maps to `bushy_tree`; an unknown kind uses
/// a neutral three-colour fallback.
pub fn paint_spec(kind: &str) -> GeneratorPaintSpec {
    let (colors, patterns, style) = match kind {
        "tree" | "bushy_tree" => (TREE_COLORS, SPOTS_SOLID_STRIPES, PaintStyle::Foliage),
        "plant" => (PLANT_COLORS, SOLID_SPOTS_STRIPES, PaintStyle::Foliage),
        "fern" => (FERN_COLORS, SOLID_STRIPES_SPOTS, PaintStyle::Foliage),
        "leafy_tree" => (LEAFY_TREE_COLORS, SOLID_SPOTS_STRIPES, PaintStyle::Foliage),
        "pine" => (PINE_COLORS, SOLID_SPOTS_STRIPES, PaintStyle::Foliage),
        "mushroom" => (MUSHROOM_COLORS, SPOTS_STRIPES_SOLID, PaintStyle::Cap),
        "coral" => (CORAL_COLORS, SOLID_SPOTS_STRIPES, PaintStyle::Foliage),
        "shell" | "spiral_shell" => (
            SHELL_COLORS,
            STRIPES_SPOTS_WAVES_SCALES_SOLID,
            PaintStyle::Banded,
        ),
        "fish" => (
            FISH_COLORS,
            STRIPES_SCALES_WAVES_SPOTS_SOLID,
            PaintStyle::Creature,
        ),
        "octopus" => (OCTOPUS_COLORS, SPOTS_STRIPES_SOLID, PaintStyle::Creature),
        "squid" => (SQUID_COLORS, SPOTS_STRIPES_SOLID, PaintStyle::Creature),
        "biped" | "biped_man" => (
            BIPED_COLORS,
            SOLID_STRIPES_CHEVRONS_CHECKER,
            PaintStyle::Biped,
        ),
        "biped_woman" => (
            BIPED_WOMAN_COLORS,
            SOLID_STRIPES_CHEVRONS_CHECKER,
            PaintStyle::Biped,
        ),
        "biped_sasquatch" => (SASQUATCH_COLORS, SOLID_STRIPES_SPOTS, PaintStyle::Biped),
        "biped_alien" => (ALIEN_COLORS, SPOTS_STRIPES_SOLID, PaintStyle::Creature),
        "quadruped" => (QUADRUPED_COLORS, SPOTS_STRIPES_SOLID, PaintStyle::Creature),
        "dog" => (DOG_COLORS, SPOTS_STRIPES_SOLID, PaintStyle::Creature),
        "cat" => (CAT_COLORS, STRIPES_SPOTS_SOLID, PaintStyle::Creature),
        "bear" => (BEAR_COLORS, SOLID_SPOTS_STRIPES, PaintStyle::Creature),
        "fox" => (FOX_COLORS, SOLID_STRIPES_SPOTS, PaintStyle::Creature),
        "koala" => (KOALA_COLORS, SOLID_SPOTS_STRIPES, PaintStyle::Creature),
        "capybara" => (CAPYBARA_COLORS, SOLID_STRIPES_SPOTS, PaintStyle::Creature),
        "snake" => (
            SNAKE_COLORS,
            STRIPES_SPOTS_SCALES_SOLID,
            PaintStyle::Creature,
        ),
        "spider" => (SPIDER_COLORS, SPOTS_STRIPES_SOLID, PaintStyle::Creature),
        "insect" => (INSECT_COLORS, SPOTS_SOLID_STRIPES, PaintStyle::Creature),
        "bird" => (BIRD_COLORS, SOLID_STRIPES_SPOTS, PaintStyle::Creature),
        "platform" | "stepped_platform" | "ramp_platform" | "round_platform"
        | "floating_platform" | "bridge_platform" => (
            PLATFORM_COLORS,
            SOLID_STRIPES_CHECKER_SPOTS,
            PaintStyle::HardSurface,
        ),
        "rock" | "boulder" => (ROCK_COLORS, SOLID_SPOTS_STRIPES, PaintStyle::Banded),
        "crystal_cluster" | "gem" | "geode" | "ore_cluster" => {
            (CRYSTAL_COLORS, STRIPES_SPOTS_SOLID, PaintStyle::Banded)
        }
        "hammer" | "wrench" | "screwdriver" | "saw" | "axe" | "shovel" | "pickaxe" => {
            (TOOL_COLORS, SOLID_STRIPES, PaintStyle::Banded)
        }
        "house" | "cabin" | "shed" | "tower" | "shop" | "barn" => (
            BUILDING_COLORS,
            SOLID_STRIPES_SCALES,
            PaintStyle::HardSurface,
        ),
        "computer" | "printer" => (
            OFFICE_ELECTRONIC_COLORS,
            SOLID_STRIPES,
            PaintStyle::HardSurface,
        ),
        "desk" | "office_chair" | "filing_cabinet" | "bookshelf" | "desk_lamp" => {
            (OFFICE_WOOD_COLORS, SOLID_STRIPES, PaintStyle::HardSurface)
        }
        "carpet" => (
            CARPET_COLORS,
            STRIPES_CHEVRONS_WAVES_CHECKER_SPOTS_SOLID,
            PaintStyle::HardSurface,
        ),
        "door" | "window" | "stairs" | "fireplace" | "kitchen_counter" | "bed" | "sofa"
        | "wall_lamp" => (INTERIOR_COLORS, SOLID_STRIPES, PaintStyle::HardSurface),
        "book" => (BOOK_COLORS, SOLID_STRIPES, PaintStyle::HardSurface),
        "umbrella" => (
            UMBRELLA_COLORS,
            STRIPES_WAVES_CHECKER_SPOTS_SOLID,
            PaintStyle::HardSurface,
        ),
        "mug" | "plate" | "lamp" | "clock" | "bucket" | "backpack" => (
            EVERYDAY_COLORS,
            SOLID_STRIPES_CHECKER,
            PaintStyle::HardSurface,
        ),
        _ => (FALLBACK_COLORS, SOLID, PaintStyle::HardSurface),
    };
    GeneratorPaintSpec {
        colors,
        patterns,
        style,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mesh::generate::KINDS;

    #[test]
    fn every_kind_has_labelled_defaults_and_valid_patterns() {
        let fallback = paint_spec("unknown_kind");
        for kind in KINDS {
            let spec = paint_spec(kind);
            assert_ne!(spec, fallback, "missing recipe for {kind}");
            let mut keys = Vec::new();
            let mut labels = Vec::new();
            for color in spec.colors {
                assert!(!color.key.is_empty(), "{kind} has an empty colour key");
                assert!(!color.label.is_empty(), "{kind} has an empty colour label");
                assert!(
                    color
                        .key
                        .bytes()
                        .all(|b| b.is_ascii_lowercase() || b == b'_'),
                    "{kind} colour key is not lowercase: {}",
                    color.key
                );
                assert!(
                    !keys.contains(&color.key),
                    "{kind} repeats key {}",
                    color.key
                );
                assert!(
                    !labels.contains(&color.label),
                    "{kind} repeats label {}",
                    color.label
                );
                keys.push(color.key);
                labels.push(color.label);
            }
            assert!(!spec.patterns.is_empty(), "{kind} has no patterns");
            let mut patterns = Vec::new();
            for &pattern in spec.patterns {
                assert!(!patterns.contains(&pattern), "{kind} repeats {pattern:?}");
                patterns.push(pattern);
                assert_eq!(GeneratorPattern::from_name(pattern.name()), Some(pattern));
            }
            assert_eq!(spec.default_pattern(), spec.patterns[0]);
            assert!(spec.has_pattern(spec.default_pattern()));
        }
        assert_eq!(paint_spec("tree"), paint_spec("bushy_tree"));
        assert!(GeneratorPattern::from_name("bands") == Some(GeneratorPattern::Stripes));
        assert!(GeneratorPattern::from_name("checks") == Some(GeneratorPattern::Checker));
        assert!(GeneratorPattern::from_name("shingles") == Some(GeneratorPattern::Scales));
        assert!(GeneratorPattern::from_name("Wave") == Some(GeneratorPattern::Waves));
        assert!(GeneratorPattern::from_name("chevron") == Some(GeneratorPattern::Chevrons));
        assert_eq!(GeneratorPattern::from_name("nope"), None);
        for (index, pattern) in GeneratorPattern::ALL.iter().enumerate() {
            assert_eq!(GeneratorPattern::from_name(pattern.name()), Some(*pattern));
            assert!(!pattern.label().is_empty());
            assert_eq!(
                GeneratorPattern::ALL
                    .iter()
                    .position(|other| other.name() == pattern.name()),
                Some(index)
            );
        }
    }
}
