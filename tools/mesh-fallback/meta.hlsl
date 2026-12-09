// SPDX-License-Identifier: GPL-3.0-or-later
// Adapted from Old Wolf (bymsec/victory-rx580 ca73519),
// crates/victory-gpu/src/indirect.rs, META_SOURCE.
//
// The mesh producer increments metadata[1] once per output group. The
// graphics stage consumes the single indexed draw at byte offset 16.
#define META_ROOT_SIGNATURE "RootConstants(num32BitConstants=2, b0), UAV(u0)"

cbuffer Parameters : register(b0) {
    uint phase;
    uint argument;
};

RWStructuredBuffer<uint> metadata : register(u0);

[RootSignature(META_ROOT_SIGNATURE)]
[numthreads(1, 1, 1)]
void main() {
    if (phase == 0) {
        metadata[0] = argument; // Maximum indices per group
        metadata[1] = 0; // Atomic group counter
        metadata[2] = 0;
        metadata[3] = 0;
        metadata[4] = 0;
        metadata[5] = 0;
        metadata[6] = 0;
        metadata[7] = 0;
        metadata[8] = 0;
    } else {
        uint groups = min(metadata[1], argument); // Scratch group capacity
        uint indices = metadata[0];
        metadata[1] = groups;
        // D3D12_DRAW_INDEXED_ARGUMENTS, including signed BaseVertexLocation = 0.
        metadata[4] = groups * indices;
        metadata[5] = uint(groups != 0 && indices != 0);
        metadata[6] = 0;
        metadata[7] = 0;
        metadata[8] = 0;
    }
}
