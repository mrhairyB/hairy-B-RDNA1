# Old Wolf indexed mesh fallback components

These sources implement the scratch layout and the GPU passes before and after mesh expansion. The components target the indexed triangle-list path in [Old Wolf](https://github.com/bymsec/victory-rx580/tree/ca735197b065c42dd2e031da073fc02719e12c9e). They are isolated so they can be compiled before changing the LARP GPU runtime.

- `layout.rs` defines the shared buffer layout and validates job inputs.
- `indirect.hlsl` reads GPU-written mesh dispatch arguments and an optional GPU count. It normalizes them to one-dimensional compute dispatches and bounds the total groups to the scratch capacity. Inactive slots are cleared.
- `meta.hlsl` initializes the group counter and turns it into a D3D12 indexed indirect draw at byte offset 16 after a mesh producer finishes.

## Integration requirements

The LARP shader crate now has `indexed_mesh_vertex_shader`, a vertex shader generator for the unpacked indexed layout. Its output passed Microsoft DXIL validation for a synthetic mesh shader with position and texture coordinates. The compute translator still needs to write matching vertex records and index triples. Pipelines with per-primitive outputs also need a separate path. The command recorder must order the conversion, metadata initialization, compute expansion, metadata finalization, and indexed draw with appropriate barriers. It must retain the scratch resources through submission fences and handle oversized jobs and per-primitive outputs before enabling fallback globally. The current converter bounds a single batch and does not replay work that exceeds its capacity.

These files are not yet called by LARP. The startup mesh-shader check remains active. No replacement executable is built by these steps.

## Build checks

Run from the LARP checkout root with Rust and Microsoft DXC on PATH.

```sh
out="$(mktemp -d)"
rustc --edition 2024 --test tools/mesh-fallback/layout.rs -o "$out/layout-tests"
"$out/layout-tests"
dxc -T cs_6_6 -E main -WX -Fo "$out/mesh-meta.dxil" tools/mesh-fallback/meta.hlsl
dxc -T cs_6_6 -E main -WX -Fo "$out/mesh-indirect.dxil" tools/mesh-fallback/indirect.hlsl
```
