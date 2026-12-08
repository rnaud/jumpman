//! A solid-colour outline round a model (`outline.wesl`): an inverted hull, the same mesh drawn again with its front faces
//! culled and pushed out a few pixels along its normals. Used for the hero in Star Swarm so it reads in a crowd.
#![allow(deprecated)]
use bevy::asset::{load_internal_asset, weak_handle};
use bevy::mesh::MeshVertexBufferLayoutRef;
use bevy::pbr::{Material, MaterialPipeline, MaterialPipelineKey, MaterialPlugin};
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, Face, RenderPipelineDescriptor, SpecializedMeshPipelineError};
use bevy::shader::ShaderRef;

const OUTLINE_SHADER: Handle<Shader> = weak_handle!("8d1f2a64-3c5e-4b7a-9e10-5f2c7d9b3a81");

/// The outline material: a colour and a width in screen pixels.
#[derive(Asset, TypePath, AsBindGroup, Clone, Debug, PartialEq)]
pub struct OutlineMat {
    /// Linear colour.
    #[uniform(0)]
    pub color: Vec4,
    /// x: width in pixels.
    #[uniform(1)]
    pub width: Vec4,
}

impl OutlineMat {
    pub fn new(color: Color, px: f32) -> Self {
        let l = color.to_linear();
        Self { color: Vec4::new(l.red, l.green, l.blue, 1.0), width: Vec4::new(px, 0.0, 0.0, 0.0) }
    }
}

impl Material for OutlineMat {
    fn vertex_shader() -> ShaderRef {
        OUTLINE_SHADER.into()
    }
    fn fragment_shader() -> ShaderRef {
        OUTLINE_SHADER.into()
    }
    fn enable_prepass() -> bool {
        false
    }
    fn enable_shadows() -> bool {
        false
    }
    fn specialize(_: &MaterialPipeline, descriptor: &mut RenderPipelineDescriptor, _: &MeshVertexBufferLayoutRef, _: MaterialPipelineKey<Self>) -> Result<(), SpecializedMeshPipelineError> {
        descriptor.primitive.cull_mode = Some(Face::Front);
        Ok(())
    }
}

pub struct OutlinePlugin;

impl Plugin for OutlinePlugin {
    fn build(&self, app: &mut App) {
        load_internal_asset!(app, OUTLINE_SHADER, "outline.wesl", Shader::from_wesl);
        app.add_plugins(MaterialPlugin::<OutlineMat>::default());
    }
}
