mod instanced;
mod procedural_mesh;
mod template_scene;

use instanced::Instanced;
use monarch_gpu::{DeviceExtensions, ExtensionPreference, ImageFormat};
use procedural_mesh::ProceduralMesh;

use crate::{
    Result,
    harness::{Commands, Frame, Manager, Targets},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TechniqueKind {
    ProceduralTask,
    ProceduralDirect,
    Instanced,
}

impl TechniqueKind {
    pub fn parse(args: impl IntoIterator<Item = String>) -> Result<Option<Self>> {
        let mut args = args.into_iter();
        let kind = match args.next().as_deref() {
            None => Self::ProceduralTask,
            Some("--help" | "-h") => {
                println!("Usage: foliage-prototype [--technique procedural-task|procedural-direct|instanced]");
                return Ok(None);
            },
            Some("--technique") => match args.next().as_deref() {
                Some("procedural-task") => Self::ProceduralTask,
                Some("procedural-direct") => Self::ProceduralDirect,
                Some("instanced") => Self::Instanced,
                _ => return Err("Expected --technique procedural-task|procedural-direct|instanced".into()),
            },
            Some(arg) => return Err(format!("Unknown argument: {arg}; use --help").into()),
        };
        if let Some(arg) = args.next() {
            return Err(format!("Unexpected argument: {arg}").into());
        }
        Ok(Some(kind))
    }

    pub fn extensions(self) -> DeviceExtensions {
        DeviceExtensions {
            mesh_shaders: match self {
                Self::Instanced => ExtensionPreference::Disabled,
                Self::ProceduralTask | Self::ProceduralDirect => ExtensionPreference::Required,
            },
        }
    }
}

pub struct Stats {
    pub records: usize,
    pub record_label: &'static str,
    pub candidates: usize,
    /// Logical dynamic GPU data, excluding allocator padding and deferred old buffers.
    pub dynamic_bytes: usize,
}

// Dispatch once at lifecycle boundaries, never per plant or per draw.
pub enum Technique {
    Procedural(ProceduralMesh),
    Instanced(Instanced),
}

impl Technique {
    pub fn new(
        kind: TechniqueKind,
        manager: &mut Manager,
        format: ImageFormat,
    ) -> Result<Self> {
        Ok(match kind {
            TechniqueKind::ProceduralTask | TechniqueKind::ProceduralDirect => Self::Procedural(ProceduralMesh::new(
                manager,
                format,
                kind == TechniqueKind::ProceduralDirect,
            )?),
            TechniqueKind::Instanced => Self::Instanced(Instanced::new(manager, format)?),
        })
    }

    pub fn name(&self) -> &'static str {
        match self {
            Self::Procedural(method) => method.name(),
            Self::Instanced(_) => "instanced",
        }
    }

    /// M only switches related mesh variants; unrelated techniques are selected at startup.
    pub fn toggle_variant(&mut self) {
        if let Self::Procedural(method) = self {
            method.toggle_variant();
        }
    }

    pub fn prepare(
        &mut self,
        manager: &mut Manager,
        frame: &Frame<'_>,
    ) -> Result<()> {
        match self {
            Self::Procedural(method) => method.prepare(manager, frame),
            Self::Instanced(method) => method.prepare(manager, frame),
        }
    }

    /// Targets contain the background in attachment layouts. Record any passes/compute
    /// needed on this graphics queue, leaving targets in their attachment layouts.
    /// Submission, presentation and the outer timing interval belong to the harness.
    pub fn record(
        &mut self,
        commands: &mut Commands,
        targets: Targets,
        frame: &Frame<'_>,
    ) -> Result<()> {
        match self {
            Self::Procedural(method) => method.record(commands, targets, frame),
            Self::Instanced(method) => method.record(commands, targets, frame),
        }
    }

    pub fn stats(&self) -> Stats {
        match self {
            Self::Procedural(method) => method.stats(),
            Self::Instanced(method) => method.stats(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(args: &[&str]) -> Result<Option<TechniqueKind>> {
        TechniqueKind::parse(args.iter().map(|arg| arg.to_string()))
    }

    #[test]
    fn startup_selection_and_requirements() {
        assert_eq!(parse(&[]).unwrap(), Some(TechniqueKind::ProceduralTask));
        for (name, expected) in [
            ("procedural-task", TechniqueKind::ProceduralTask),
            ("procedural-direct", TechniqueKind::ProceduralDirect),
            ("instanced", TechniqueKind::Instanced),
        ] {
            assert_eq!(parse(&["--technique", name]).unwrap(), Some(expected));
        }
        assert_eq!(
            TechniqueKind::Instanced.extensions().mesh_shaders,
            ExtensionPreference::Disabled
        );
        assert_eq!(
            TechniqueKind::ProceduralTask.extensions().mesh_shaders,
            ExtensionPreference::Required
        );
        assert!(parse(&["--help"]).unwrap().is_none());
    }

    #[test]
    fn invalid_startup_arguments_fail() {
        for args in [
            vec!["--technique"],
            vec!["--technique", "unknown"],
            vec!["--unknown"],
            vec!["--technique", "instanced", "extra"],
        ] {
            assert!(parse(&args).is_err());
        }
    }
}
