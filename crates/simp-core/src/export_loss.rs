//! Shared pre-export loss warning.
//!
//! One preflight decides what each export target leaves out. The GUI, CLI,
//! script runner and tests all use the same report.

use serde_json::{Value, json};

use crate::hair::Hair;
use crate::mesh::Mesh;
use crate::paint::{Channel, Paint};
use crate::rig::{Animation, Pose, Rig};

/// Export destination the preflight checks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExportTarget {
    Glb,
    Obj,
    ImpostorCard,
    VectorUvs,
}

impl ExportTarget {
    /// Every target in a stable order.
    pub const ALL: [ExportTarget; 4] = [
        ExportTarget::Glb,
        ExportTarget::Obj,
        ExportTarget::ImpostorCard,
        ExportTarget::VectorUvs,
    ];

    /// Stable snake_case id for JSON.
    pub fn id(self) -> &'static str {
        match self {
            Self::Glb => "glb",
            Self::Obj => "obj",
            Self::ImpostorCard => "impostor_card",
            Self::VectorUvs => "vector_uvs",
        }
    }

    /// Plain display name used in warning text.
    pub fn label(self) -> &'static str {
        match self {
            Self::Glb => "GLB",
            Self::Obj => "OBJ",
            Self::ImpostorCard => "impostor card",
            Self::VectorUvs => "Vector UVs",
        }
    }
}

/// One feature the target leaves out.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LossItem {
    /// Stable snake_case id.
    pub id: String,
    /// Plain words for the user.
    pub text: String,
}

/// What one target leaves out for one document.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LossReport {
    pub target: ExportTarget,
    pub items: Vec<LossItem>,
}

impl LossReport {
    /// True when the export must be confirmed before it writes anything.
    pub fn confirm_required(&self) -> bool {
        !self.items.is_empty()
    }

    /// Warning text for a terminal or status line.
    pub fn plain_text(&self) -> String {
        let label = self.target.label();
        if self.items.is_empty() {
            return format!("Exporting as {label} leaves nothing out.");
        }
        let mut text = format!("Exporting as {label} will leave out:");
        for item in &self.items {
            text.push_str("\n- ");
            text.push_str(&item.text);
        }
        text
    }

    /// Report JSON shared by commands, CLI and tests.
    pub fn to_json(&self) -> Value {
        json!({
            "target": self.target.id(),
            "confirm_required": self.confirm_required(),
            "items": self
                .items
                .iter()
                .map(|item| json!({"id": item.id, "text": item.text}))
                .collect::<Vec<_>>(),
        })
    }
}

/// Document content the preflight inspects.
pub struct ExportContent<'a> {
    pub mesh: &'a Mesh,
    pub hair: &'a Hair,
    pub paint: &'a Paint,
    pub rig: &'a Rig,
    pub animation: &'a Animation,
    pub pose: &'a Pose,
}

fn item(items: &mut Vec<LossItem>, id: &str, text: &str) {
    items.push(LossItem {
        id: id.to_string(),
        text: text.to_string(),
    });
}

/// Vector UVs export needs an unwrapped Vector document.
pub fn vector_uvs_available(paint: &Paint) -> Result<(), String> {
    if paint.is_unwrapped_vector() {
        Ok(())
    } else {
        Err("Vector UVs export needs an unwrapped Vector document".into())
    }
}

/// Decide what `target` leaves out for `content`.
///
/// Returns `Err` only for an invalid target state. `VectorUvs` needs an
/// unwrapped Vector document; every other target returns a report.
pub fn preflight(target: ExportTarget, content: &ExportContent<'_>) -> Result<LossReport, String> {
    match target {
        ExportTarget::VectorUvs => {
            vector_uvs_available(content.paint)?;
        }
        ExportTarget::Glb | ExportTarget::Obj | ExportTarget::ImpostorCard => {}
    }
    let vector = content.paint.is_unwrapped_vector();
    let mut items = Vec::new();

    // Fixed order: vector items, mesh, baked maps, occlusion, hair, rig, pose,
    // animation. Vector UVs keeps the editable vector paint, so it lists no
    // Vector loss rows.
    if vector && target != ExportTarget::VectorUvs {
        item(
            &mut items,
            "vector_layers",
            "Editable vector layers are lost: the export bakes paint to fixed PNG images.",
        );
        item(
            &mut items,
            "vector_editing",
            "Vector shape editing is lost: the exported paint cannot be edited as shapes.",
        );
        item(
            &mut items,
            "resolution_independence",
            "Resolution independence is lost: the baked PNG maps have one fixed size.",
        );
    }
    match target {
        ExportTarget::ImpostorCard => {
            if !content.mesh.is_empty() {
                item(
                    &mut items,
                    "mesh",
                    "Mesh geometry is lost: the card is one quad with a baked atlas.",
                );
            }
            if content.paint.is_active() {
                item(
                    &mut items,
                    "baked_pbr_maps",
                    "Painted surface detail and separate PBR maps are lost: the card keeps only the flat mesh colour and hair.",
                );
            }
        }
        ExportTarget::VectorUvs => {
            if !content.mesh.is_empty() {
                item(
                    &mut items,
                    "mesh",
                    "Mesh geometry is lost: Vector UVs export writes UV art only.",
                );
            }
            if vector {
                item(
                    &mut items,
                    "baked_pbr_maps",
                    "Baked PBR maps are lost, including the normal map: Vector UVs export writes vector paint and UV art only.",
                );
            }
        }
        ExportTarget::Glb | ExportTarget::Obj => {}
    }
    if target == ExportTarget::Obj
        && content.paint.is_active()
        && content.paint.channel_painted(Channel::Occlusion)
    {
        item(
            &mut items,
            "occlusion",
            "Occlusion is lost: OBJ and MTL cannot carry an occlusion map.",
        );
    }
    if target == ExportTarget::ImpostorCard && !content.hair.is_empty() {
        item(
            &mut items,
            "hair",
            "Hair guides are lost: the card keeps only the rendered look.",
        );
    }
    if target == ExportTarget::VectorUvs && !content.hair.is_empty() {
        item(
            &mut items,
            "hair",
            "Hair is lost: Vector UVs export writes UV art only.",
        );
    }
    if !content.rig.skeleton().is_empty() {
        item(
            &mut items,
            "rig",
            "Rig and skin weights are lost: this export does not carry a rig.",
        );
    }
    if target != ExportTarget::VectorUvs && !content.pose.is_rest() {
        item(
            &mut items,
            "pose",
            "Current pose is lost: the export uses the rest shape.",
        );
    }
    if !content.animation.is_empty() {
        item(
            &mut items,
            "animation",
            "Animation clips are lost: this export does not carry animation.",
        );
    }

    Ok(LossReport { target, items })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hair::HairSettings;
    use crate::mesh::{FaceId, Selection, primitives};
    use crate::paint::PaintFillOptions;
    use glam::Vec3;

    fn empty_content<'a>(
        mesh: &'a Mesh,
        hair: &'a Hair,
        paint: &'a Paint,
        rig: &'a Rig,
        animation: &'a Animation,
        pose: &'a Pose,
    ) -> ExportContent<'a> {
        ExportContent {
            mesh,
            hair,
            paint,
            rig,
            animation,
            pose,
        }
    }

    fn ids(report: &LossReport) -> Vec<&str> {
        report.items.iter().map(|item| item.id.as_str()).collect()
    }

    #[test]
    fn empty_content_leaves_nothing_out() {
        let mesh = Mesh::default();
        let hair = Hair::default();
        let paint = Paint::default();
        let rig = Rig::new(0);
        let animation = Animation::default();
        let pose = Pose::new(0);
        let content = empty_content(&mesh, &hair, &paint, &rig, &animation, &pose);
        for target in [
            ExportTarget::Glb,
            ExportTarget::Obj,
            ExportTarget::ImpostorCard,
        ] {
            let report = preflight(target, &content).expect("report");
            assert!(!report.confirm_required());
            assert!(report.items.is_empty());
            assert_eq!(
                report.plain_text(),
                format!("Exporting as {} leaves nothing out.", target.label())
            );
            assert_eq!(report.to_json()["confirm_required"], false);
            assert_eq!(report.to_json()["target"], target.id());
            assert_eq!(report.to_json()["items"], json!([]));
        }
        assert_eq!(ExportTarget::Glb.label(), "GLB");
    }

    #[test]
    fn card_report_lists_mesh_paint_hair_rig_pose_and_animation_in_order() {
        let mesh = primitives::cube(1.0);
        let mut hair = Hair::new(HairSettings {
            count: 4,
            segments: 2,
            ..HairSettings::default()
        });
        hair.grow(&mesh, &Selection::faces([FaceId::new(0)]))
            .expect("grow");
        let paint = Paint::unwrap(&mesh, 64).expect("unwrap");
        let rig = Rig::auto_bone(&mesh).expect("bones");
        let mut pose = Pose::new(rig.skeleton().bone_count());
        pose.set_translation(0, Vec3::new(0.1, 0.0, 0.0))
            .expect("pose");
        let mut animation = Animation::default();
        animation
            .set_key(0, 0.0, Vec3::new(0.0, 0.0, 0.0))
            .expect("key");
        let content = empty_content(&mesh, &hair, &paint, &rig, &animation, &pose);

        let card = preflight(ExportTarget::ImpostorCard, &content).expect("card report");
        assert_eq!(
            ids(&card),
            vec!["mesh", "baked_pbr_maps", "hair", "rig", "pose", "animation"]
        );
        assert_eq!(
            card.plain_text(),
            "Exporting as impostor card will leave out:\n- Mesh geometry is lost: the card is one quad with a baked atlas.\n- Painted surface detail and separate PBR maps are lost: the card keeps only the flat mesh colour and hair.\n- Hair guides are lost: the card keeps only the rendered look.\n- Rig and skin weights are lost: this export does not carry a rig.\n- Current pose is lost: the export uses the rest shape.\n- Animation clips are lost: this export does not carry animation."
        );
        let json = card.to_json();
        assert_eq!(json["target"], "impostor_card");
        assert_eq!(json["confirm_required"], true);
        assert_eq!(json["items"][0]["id"], "mesh");

        let glb = preflight(ExportTarget::Glb, &content).expect("glb report");
        assert_eq!(ids(&glb), vec!["rig", "pose", "animation"]);
        let obj = preflight(ExportTarget::Obj, &content).expect("obj report");
        assert_eq!(ids(&obj), vec!["rig", "pose", "animation"]);
    }

    #[test]
    fn obj_occlusion_is_listed_only_when_occlusion_is_painted() {
        let mesh = primitives::cube(1.0);
        let mut paint = Paint::unwrap(&mesh, 64).expect("unwrap");
        let rig = Rig::new(0);
        let pose = Pose::new(0);
        let hair = Hair::default();
        let animation = Animation::default();
        let content = empty_content(&mesh, &hair, &paint, &rig, &animation, &pose);
        assert!(
            preflight(ExportTarget::Obj, &content)
                .expect("report")
                .items
                .is_empty()
        );
        paint
            .fill(&PaintFillOptions {
                channel: Channel::Occlusion,
                layer: 0,
                color: [0, 0, 0],
                value: 0.2,
                erase: false,
                invert: false,
                uv: None,
            })
            .expect("occlusion fill");
        paint
            .fill(&PaintFillOptions {
                channel: Channel::Emissive,
                layer: 0,
                color: [255, 128, 32],
                value: 0.0,
                erase: false,
                invert: false,
                uv: None,
            })
            .expect("emissive fill");
        let content = empty_content(&mesh, &hair, &paint, &rig, &animation, &pose);
        let obj = preflight(ExportTarget::Obj, &content).expect("obj report");
        assert_eq!(ids(&obj), vec!["occlusion"]);
        let glb = preflight(ExportTarget::Glb, &content).expect("glb report");
        assert!(glb.items.is_empty());
        let card = preflight(ExportTarget::ImpostorCard, &content).expect("card report");
        assert_eq!(ids(&card), vec!["mesh", "baked_pbr_maps"]);
        let vector = preflight(ExportTarget::VectorUvs, &content)
            .expect_err("Pixel paint cannot export Vector UVs");
        assert_eq!(
            vector,
            "Vector UVs export needs an unwrapped Vector document"
        );
        assert_eq!(
            vector_uvs_available(&paint).expect_err("Pixel paint cannot export Vector UVs"),
            "Vector UVs export needs an unwrapped Vector document"
        );
    }
}
