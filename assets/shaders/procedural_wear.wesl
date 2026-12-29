import bevy_pbr::render::{
    forward_io::{FragmentOutput, VertexOutput},
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{alpha_discard, apply_pbr_lighting, main_pass_post_lighting_processing},
    pbr_types::STANDARD_MATERIAL_FLAGS_UNLIT_BIT,
};

struct ProceduralWearUniform {
    // x: noise_scale, y: roughness_min, z: roughness_max, w: floor_y
    params_a: vec4<f32>,
    // x: contact_ao_height, y: contact_ao_strength, z: albedo_variation, w: top_dust_strength
    params_b: vec4<f32>,
    // xyz: dust_tint (linear rgb), w: reflectance_cap
    dust_tint: vec4<f32>,
}

@group(constants::MATERIAL_BIND_GROUP) @binding(100)
var<uniform> wear: ProceduralWearUniform;

// Pure-math 3D hash & value noise (zero textures, zero extra samplers).
fn hash31(p: vec3<f32>) -> f32 {
    var q = fract(p * 0.1031);
    q += dot(q, q.yzx + 33.33);
    return fract((q.x + q.y) * q.z);
}

fn value_noise_3d(p: vec3<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);

    let n000 = hash31(i + vec3<f32>(0.0, 0.0, 0.0));
    let n100 = hash31(i + vec3<f32>(1.0, 0.0, 0.0));
    let n010 = hash31(i + vec3<f32>(0.0, 1.0, 0.0));
    let n110 = hash31(i + vec3<f32>(1.0, 1.0, 0.0));
    let n001 = hash31(i + vec3<f32>(0.0, 0.0, 1.0));
    let n101 = hash31(i + vec3<f32>(1.0, 0.0, 1.0));
    let n011 = hash31(i + vec3<f32>(0.0, 1.0, 1.0));
    let n111 = hash31(i + vec3<f32>(1.0, 1.0, 1.0));

    let nx00 = mix(n000, n100, u.x);
    let nx10 = mix(n010, n110, u.x);
    let nx01 = mix(n001, n101, u.x);
    let nx11 = mix(n011, n111, u.x);

    let nxy0 = mix(nx00, nx10, u.y);
    let nxy1 = mix(nx01, nx11, u.y);
    return mix(nxy0, nxy1, u.z);
}

fn fbm3(p: vec3<f32>) -> f32 {
    var sum = 0.0;
    var amp = 0.55;
    var pos = p;
    for (var i = 0; i < 3; i = i + 1) {
        sum += amp * value_noise_3d(pos);
        pos = pos * 2.07 + vec3<f32>(13.7, 7.1, 19.3);
        amp *= 0.48;
    }
    return clamp(sum / 0.94, 0.0, 1.0);
}

@fragment
fn fragment(
    in: VertexOutput,
    @builtin(front_facing) is_front: bool,
) -> FragmentOutput {
    var pbr_input = pbr_input_from_standard_material(in, is_front);

    pbr_input.material.base_color = alpha_discard(
        pbr_input.material.flags,
        pbr_input.material.alpha_cutoff,
        pbr_input.material.base_color
    );

    // Wrap world coordinates into [0, 256) to prevent float drift far from origin.
    let wrapped_world = fract(in.world_position.xyz / 256.0) * 256.0;
    let scale = wear.params_a.x;
    let macro_n = fbm3(wrapped_world * scale);
    let micro_n = value_noise_3d(wrapped_world * (scale * 5.2) + vec3<f32>(4.2, 9.1, 2.7));
    let combined_n = mix(macro_n, micro_n, 0.35);

    // 1. Matte dielectric roughness (typically 0.84..0.97) + capped specular reflectance.
    let rough_min = wear.params_a.y;
    let rough_max = wear.params_a.z;
    pbr_input.material.perceptual_roughness = mix(rough_min, rough_max, combined_n);
    pbr_input.material.reflectance = min(pbr_input.material.reflectance, vec3<f32>(wear.dust_tint.w));

    // 2. Subtle albedo mottling so flat colors stop reading like injection-molded plastic.
    let var_amt = wear.params_b.z;
    let grime_shift = 1.0 + (combined_n - 0.5) * 2.0 * var_amt;
    var color = pbr_input.material.base_color.rgb * grime_shift;

    // 3. Upward-facing dry dust / chalky wear based on world normal Y.
    let world_n = normalize(in.world_normal);
    let up_mask = smoothstep(0.45, 0.92, world_n.y) * smoothstep(0.32, 0.78, macro_n);
    color = mix(color, wear.dust_tint.rgb, up_mask * wear.params_b.w);

    // 4. Ground contact AO + dirt skirt near floor_y (stops assets from floating).
    let height_above_floor = max(in.world_position.y - wear.params_a.w, 0.0);
    let ao_h = max(wear.params_b.x, 0.001);
    let noisy_h = height_above_floor + (macro_n - 0.5) * 0.14 * ao_h;
    let contact_mask = 1.0 - smoothstep(0.0, ao_h, noisy_h);
    let ao_factor = 1.0 - contact_mask * wear.params_b.y;
    color = mix(color * ao_factor, wear.dust_tint.rgb * 0.35, contact_mask * 0.25);

    pbr_input.material.base_color = vec4<f32>(max(color, vec3<f32>(0.0)), pbr_input.material.base_color.a);

    var out: FragmentOutput;
    if (pbr_input.material.flags & STANDARD_MATERIAL_FLAGS_UNLIT_BIT) == 0u {
        out.color = apply_pbr_lighting(pbr_input);
    } else {
        out.color = pbr_input.material.base_color;
    }
    out.color = main_pass_post_lighting_processing(pbr_input, out.color);
    return out;
}
