# Bevy 0.20 Zero-Texture Procedural Wear Demo

Minimal reproducible companion project demonstrating how to remove the uniform "plastic" look from untextured free or AI-generated 3D assets in **Bevy 0.20.1** using `ExtendedMaterial<StandardMaterial, ProceduralWearExtension>` and pure-math WESL — with **zero additional texture bindings or samplers**.

## What the Shader Does (`assets/shaders/procedural_wear.wesl`)

1. **World-space coordinate wrapping (`fract(world_pos / 256.0) * 256.0`)** to avoid float precision drift far from the origin.
2. **Pure-math 3D Value Noise + 3-octave FBM** driving subtle albedo variation and pushing `perceptual_roughness` into a matte dielectric range (`0.84–0.97`) while capping specular `reflectance`.
3. **Upward-facing dry dust** driven by `world_normal.y`.
4. **Ground contact AO & dirt skirt** driven by `world_position.y - floor_y` so static props sit grounded instead of floating.

## Run Locally

```bash
# Interactive side-by-side window (Left: StandardMaterial | Right: ProceduralWearExtension)
cargo run

# Capture a 1600x900 side-by-side PNG automatically
cargo run -- --capture comparison.png

# Verify zero texture/sampler bindings & parameter ranges
cargo test
```
