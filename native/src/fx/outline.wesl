// A solid-colour inverted hull: the mesh drawn again with its front faces culled and every vertex pushed out along its
// normal by a fixed number of pixels on screen, so a thin rim of the colour shows round the model's silhouette (the
// hero's outline in Star Swarm). Skinned meshes are skinned like the original.
import bevy_pbr::render::{
    mesh_functions,
    skinning,
    forward_io::{Vertex, decompress_vertex},
    view_transformations::position_world_to_clip,
    mesh_view_bindings::view,
};

// rgb: colour (linear).
@group(3) @binding(0) var<uniform> color: vec4<f32>;
// x: width in pixels.
@group(3) @binding(1) var<uniform> width: vec4<f32>;

struct HullOut {
    @builtin(position) position: vec4<f32>,
}

@vertex
fn vertex(vertex_no_morph: Vertex) -> HullOut {
    var out: HullOut;
    let v = decompress_vertex(vertex_no_morph, vertex_no_morph.instance_index);
@if(SKINNED)
    var m = skinning::skin_model(v.joint_indices, v.joint_weights, vertex_no_morph.instance_index);
@else
    var m = mesh_functions::get_world_from_local(vertex_no_morph.instance_index);
    let wp = mesh_functions::mesh_position_local_to_world(m, vec4<f32>(v.position, 1.0)).xyz;
    var clip = position_world_to_clip(wp);
    var n = vec3<f32>(0.0);
@if(VERTEX_NORMALS && SKINNED)
    n = skinning::skin_normals(m, v.normal);
@if(VERTEX_NORMALS && !SKINNED)
    n = mesh_functions::mesh_normal_local_to_world(v.normal, vertex_no_morph.instance_index);
    if (dot(n, n) > 1e-8 && clip.w > 0.01) {
        let tip = position_world_to_clip(wp + normalize(n) * 0.02);
        let d = (tip.xy / tip.w - clip.xy / clip.w) * view.viewport.zw;
        if (dot(d, d) > 1e-10) {
            clip = vec4<f32>(clip.xy + normalize(d) * width.x * 2.0 / view.viewport.zw * clip.w, clip.z, clip.w);
        }
    }
    out.position = clip;
    return out;
}

@fragment
fn fragment(in: HullOut) -> @location(0) vec4<f32> {
    return vec4<f32>(color.rgb, 1.0);
}
