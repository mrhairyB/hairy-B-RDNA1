// SPDX-License-Identifier: GPL-3.0-or-later
//! Vertex pulling for the indexed, unpacked Old Wolf mesh output layout.
//! The addressing scheme follows bymsec/victory-rx580 ca73519. Signature
//! extraction follows Ajamix/victory-rdna1 f511bea.

use super::bitcode::{Attr, Bin, Cast, Term};
use super::container::SigElement;
use super::shader::Shader;
use crate::ShaderError;
use crate::dxbc::{Container, FourCC};

/// Layout shared with the future compute producer and the host scratch slot.
/// An index is `group * vertices_per_group + local_vertex`.
#[derive(Debug, Clone, Copy)]
pub struct IndexedMeshVertexLayout {
    pub vertices_per_group: u32,
    pub group_stride: u32,
    pub vertices_offset: u32,
    pub vertex_stride: u32,
    /// Bind the scratch buffer at this root SRV register in ROOT_CBV_SPACE.
    pub scratch_srv: u8,
}

/// Generate a VS without requiring a native mesh pipeline on the host.
pub fn indexed_mesh_vertex_shader(
    mesh_dxil: &[u8],
    layout: IndexedMeshVertexLayout,
) -> Result<Vec<u8>, ShaderError> {
    let container = Container::parse(mesh_dxil)?;
    if let Some(part) = container.part(FourCC::PSG1)
        && super::signature(part.data)?.iter().any(|e| !matches!(e.kind, 10 | 30))
    {
        return Err(unsupported("indexed mesh fallback needs per-vertex outputs"));
    }
    let output = container
        .part(FourCC::OSG1)
        .ok_or_else(|| unsupported("missing mesh vertex signature"))?;
    build(super::signature(output.data)?, layout)
}

fn unsupported(what: &'static str) -> ShaderError {
    ShaderError::Unsupported { offset: 0, what }
}

fn build(mut outputs: Vec<SigElement>, layout: IndexedMeshVertexLayout) -> Result<Vec<u8>, ShaderError> {
    let IndexedMeshVertexLayout {
        vertices_per_group,
        group_stride,
        vertices_offset,
        vertex_stride,
        scratch_srv,
    } = layout;
    let ends_at = vertices_per_group.checked_mul(vertex_stride)
        .and_then(|size| vertices_offset.checked_add(size));
    if !(1..=256).contains(&vertices_per_group)
        || vertex_stride == 0
        || [vertex_stride, group_stride, vertices_offset].iter().any(|n| n % 4 != 0)
        || ends_at.is_none_or(|end| end > group_stride)
    {
        return Err(unsupported("invalid indexed mesh vertex layout"));
    }
    if outputs.is_empty() || outputs.iter().any(|e| {
        e.row.is_none_or(|row| row >= 32)
            || e.cols == 0
            || u16::from(e.col) + u16::from(e.cols) > 4
            || (e.row.unwrap_or(0) * 4 + u32::from(e.col) + u32::from(e.cols)) * 4 > vertex_stride
    }) {
        return Err(unsupported("mesh vertex signature does not fit scratch layout"));
    }
    for e in &mut outputs {
        e.interp = match (e.kind, e.comp) {
            (3, _) => 4,
            (0 | 6 | 7, 9) => 2,
            (0, _) => 1,
            _ => 0,
        };
        e.usage = (1 << e.cols) - 1;
    }

    let mut s = Shader::new(false);
    s.inputs = vec![SigElement {
        name: "SV_VertexID".into(), index: 0, kind: 1, comp: 5,
        interp: 0, row: Some(0), col: 0, cols: 1, usage: 1, half: false,
    }];
    s.outputs = outputs.clone();
    let b = s.entry;
    let scratch = s.root_srv_handle(scratch_srv);
    let undef = s.m.undef(s.t.i32);
    let zero = s.m.i32(0);
    let col_zero = s.m.i8(0);
    let vertex_id = s.op(b, "loadInput.i32", Attr::ReadNone, s.t.i32, 4, &[zero, zero, col_zero, undef]);
    let vertices = s.m.i32(vertices_per_group);
    let group = s.m.bin(b, Bin::UDiv, vertex_id, vertices);
    let local = s.m.bin(b, Bin::URem, vertex_id, vertices);
    let group_stride = s.m.i32(group_stride);
    let vertex_stride = s.m.i32(vertex_stride);
    let start = s.m.i32(vertices_offset);
    let group = s.m.bin(b, Bin::Mul, group, group_stride);
    let local = s.m.bin(b, Bin::Mul, local, vertex_stride);
    let vertex = s.m.bin(b, Bin::Add, group, local);
    let vertex = s.m.bin(b, Bin::Add, vertex, start);
    let mask = s.m.i8(1);
    let alignment = s.m.i32(4);
    for (id, e) in outputs.iter().enumerate() {
        let row = e.row.expect("validated signature");
        for col in 0..e.cols {
            let byte = s.m.i32((row * 4 + u32::from(e.col) + u32::from(col)) * 4);
            let address = s.m.bin(b, Bin::Add, vertex, byte);
            let loaded = s.op(b, "rawBufferLoad.f32", Attr::ReadOnly, s.t.res_ret, 139,
                &[scratch, address, undef, mask, alignment]);
            let float = s.m.extract(b, loaded, 0);
            let (op, value) = if e.comp == 9 {
                ("storeOutput.f32", float)
            } else {
                ("storeOutput.i32", s.m.cast(b, Cast::Bitcast, float, s.t.i32))
            };
            let args = [s.m.i32(id as u32), zero, s.m.i8(col), value];
            s.op(b, op, Attr::NoUnwind, s.t.void, 5, &args);
        }
    }
    s.m.terminate(b, Term::Ret);
    Ok(s.finish())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn position() -> SigElement {
        SigElement {
            name: "SV_Position".into(), index: 0, kind: 3, comp: 9,
            interp: 0, row: Some(0), col: 0, cols: 4, usage: 0, half: false,
        }
    }

    #[test]
    fn emits_an_indexed_vertex_signature() {
        let layout = IndexedMeshVertexLayout {
            vertices_per_group: 3, group_stride: 64, vertices_offset: 16,
            vertex_stride: 16, scratch_srv: 0,
        };
        let bytes = build(vec![position()], layout).unwrap();
        let c = Container::parse(&bytes).unwrap();
        assert_eq!(c.part(FourCC::DXIL).unwrap().data[..4], [0x66, 0, 1, 0]);
        let inputs = super::super::signature(c.part(FourCC::ISG1).unwrap().data).unwrap();
        let outputs = super::super::signature(c.part(FourCC::OSG1).unwrap().data).unwrap();
        assert_eq!(inputs[0].name, "SV_VertexID");
        assert_eq!(outputs[0].name, "SV_Position");
        assert!(build(vec![position()], IndexedMeshVertexLayout { group_stride: 60, ..layout }).is_err());
        assert!(build(vec![position()], IndexedMeshVertexLayout { vertex_stride: 12, ..layout }).is_err());
    }
}
