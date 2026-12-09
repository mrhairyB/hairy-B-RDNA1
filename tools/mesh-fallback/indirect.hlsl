// SPDX-License-Identifier: GPL-3.0-or-later
// Uses the one-dimensional mesh record convention from Old Wolf (ca73519),
// crates/victory-gpu/src/indirect.rs. A sequential bounds pass preserves draw
// order and the geometry slot budget. It is a correctness-first baseline.
#define INDIRECT_ROOT_SIGNATURE "RootConstants(num32BitConstants=5, b0), SRV(t0), SRV(t1), UAV(u0)"

cbuffer Parameters : register(b0) {
    uint source_word;
    uint stride_words;
    uint records;
    uint count_word;
    uint capacity;
};

StructuredBuffer<uint> source : register(t0);
StructuredBuffer<uint> source_count : register(t1);
RWStructuredBuffer<uint> dispatches : register(u0);

[RootSignature(INDIRECT_ROOT_SIGNATURE)]
[numthreads(1, 1, 1)]
void main() {
    uint active = records;
    if (count_word != 0xffffffffu) {
        active = min(active, source_count[count_word]);
    }
    uint remaining = capacity;
    for (uint i = 0; i < records; ++i) {
        uint groups = 0;
        if (i < active && remaining != 0) {
            // Only X matters for these records. Leave unfilled records empty.
            uint requested = source[source_word + i * stride_words];
            if (requested <= 65535u) {
                groups = min(remaining, requested);
                remaining -= groups;
            }
        }
        uint at = i * 3;
        dispatches[at] = groups;
        dispatches[at + 1] = uint(groups != 0);
        dispatches[at + 2] = uint(groups != 0);
    }
}
