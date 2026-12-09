# Hairy-B RDNA1

Experimental compatibility-layer patches for LARP AMD. This checkout is a patch stack for upstream [v1.3.0-amd-rc.2](https://github.com/larpcity/larp/releases/tag/v1.3.0-amd-rc.2) (`551cf8e`).

## Current status

The stack backports computed barycentrics from [LARP PR #684](https://github.com/larpcity/larp/pull/684) and makes the startup capability check honor that fallback. It preserves the independent mesh-shader capability check. Full gameplay on an RX 5700 XT remains pending.

Apply both commits to a clean checkout of the upstream tag:

```sh
git am --3way /path/to/patches/larp-amd-rdna1-prerequisites.patch
```

The shader crate passed `cargo check --locked --target x86_64-pc-windows-msvc -p larp-shader --features blake3/pure`. Complete Windows linking and a gameplay run remain unverified.

## Mesh fallback comparison

| Source | Role |
|---|---|
| [Old Wolf](https://github.com/bymsec/victory-rx580), `ca73519` | Primary gameplay reference for the RX 5700 XT. Its indexed emulation uses GPU-generated index and indirect argument buffers. The maturity comes with dependencies on Victory's scratch slots, barriers, root binding and submission model. |
| [maybeasuperstar/rdna1](https://github.com/maybeasuperstar/rdna1), `4c42483` | Reference for indirect command conversion and separate scratch allocation. Its smaller focused modules provide a useful starting point for integrating indirect draws. |
| [Ajamix/victory-rdna1](https://github.com/Ajamix/victory-rdna1), `f511bea` | Smaller Windows reference for mesh-to-compute translation and the generated vertex shader. Its direct and batched paths share a large scratch ring. |
| [ITzNomadic run report](https://github.com/4lwayz/portwatch-vi/issues/363) | Independent comparison for in-world frame rate and stability. The original donor checkout could not be fetched anonymously. |

The intended LARP implementation needs to lower mesh output to compute, bind a matching vertex shader, map native and indirect mesh commands into compute and graphics commands, and retire scratch allocations with LARP's submission fences. The geometry patch is still open upstream in [LARP #417](https://github.com/larpcity/larp/issues/417).

Upstream code and the ported PR are offered under their original GPL terms. See the upstream license for details.
