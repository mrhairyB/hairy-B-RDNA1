// SPDX-License-Identifier: GPL-3.0-or-later
//! Indexed scratch layout for the Old Wolf mesh-to-compute path.
//! Based on bymsec/victory-rx580 ca73519, crates/victory-gpu/src/pipeline/host.rs.

pub const META_BYTES: u64 = 36;
pub const INDEXED_DRAW_OFFSET: u64 = 16;
pub const MAX_GROUPS: u64 = 65_535;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IndexedScratch {
    pub capacity: u32,
    pub index_offset: u32,
    pub index_bytes: u32,
    pub indices_per_group: u32,
}

impl IndexedScratch {
    /// All group data precedes the index region. Bounds keep both regions
    /// addressable by the shader's 32-bit byte offsets and D3D12 index view.
    pub fn for_slot(slot_bytes: u64, group_stride: u32, max_primitives: u32) -> Option<Self> {
        if group_stride == 0 || group_stride % 4 != 0 || !(1..=256).contains(&max_primitives) {
            return None;
        }
        let indices_per_group = max_primitives * 3;
        let index_stride = u64::from(indices_per_group) * 4;
        let bytes_per_group = u64::from(group_stride) + index_stride;
        let capacity = (slot_bytes.min(u64::from(u32::MAX)) / bytes_per_group).min(MAX_GROUPS);
        if capacity == 0 {
            return None;
        }
        Some(Self {
            capacity: capacity as u32,
            index_offset: u32::try_from(capacity * u64::from(group_stride)).ok()?,
            index_bytes: u32::try_from(capacity * index_stride).ok()?,
            indices_per_group,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fits_two_complete_groups_with_indices_after_the_vertex_region() {
        assert_eq!(
            IndexedScratch::for_slot(154, 64, 1),
            Some(IndexedScratch {
                capacity: 2,
                index_offset: 128,
                index_bytes: 24,
                indices_per_group: 3,
            })
        );
    }

    #[test]
    fn rejects_empty_or_misaligned_layouts() {
        assert_eq!(IndexedScratch::for_slot(75, 64, 1), None);
        assert_eq!(IndexedScratch::for_slot(1024, 0, 1), None);
        assert_eq!(IndexedScratch::for_slot(1024, 63, 1), None);
        assert_eq!(IndexedScratch::for_slot(1024, 64, 0), None);
        assert_eq!(IndexedScratch::for_slot(1024, 64, 257), None);
    }

    #[test]
    fn caps_groups_and_keeps_shader_addresses_in_range() {
        let small = IndexedScratch::for_slot(u64::MAX, 4, 1).unwrap();
        assert_eq!(u64::from(small.capacity), MAX_GROUPS);
        let large = IndexedScratch::for_slot(u64::MAX, 0xffff_fff0, 1).unwrap();
        assert_eq!(large.capacity, 1);
        assert!(large.index_offset.checked_add(large.index_bytes).is_some());
    }

    #[test]
    fn indexed_draw_record_fits_metadata() {
        assert_eq!(INDEXED_DRAW_OFFSET + 5 * 4, META_BYTES);
    }
}

/// Maximum source records processed by a single baseline converter job.
pub const MAX_INDIRECT_RECORDS: u32 = 256;
pub const DISPATCH_BYTES: u32 = 12;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C)]
pub struct IndirectConstants {
    pub source_word: u32,
    pub stride_words: u32,
    pub records: u32,
    /// A value of u32::MAX means the job has no GPU count buffer.
    pub count_word: u32,
    pub capacity: u32,
}

impl IndirectConstants {
    pub fn new(
        source: (u64, u64),
        stride: u32,
        records: u32,
        count: Option<(u64, u64)>,
        scratch: IndexedScratch,
    ) -> Option<Self> {
        let (source_offset, source_len) = source;
        if source_offset % 4 != 0
            || stride < DISPATCH_BYTES
            || stride % 4 != 0
            || !(1..=MAX_INDIRECT_RECORDS).contains(&records)
        {
            return None;
        }
        let span = u64::from(records - 1) * u64::from(stride) + 4;
        let end = source_offset.checked_add(span)?;
        if end > source_len || end / 4 > u64::from(u32::MAX) {
            return None;
        }

        let count_word = match count {
            None => u32::MAX,
            Some((offset, len)) => {
                if offset % 4 != 0 || offset.checked_add(4)? > len {
                    return None;
                }
                let word = u32::try_from(offset / 4).ok()?;
                if word == u32::MAX {
                    return None;
                }
                word
            }
        };

        Some(Self {
            source_word: u32::try_from(source_offset / 4).ok()?,
            stride_words: stride / 4,
            records,
            count_word,
            capacity: scratch.capacity,
        })
    }
}

#[cfg(test)]
mod indirect_tests {
    use super::*;

    fn scratch() -> IndexedScratch {
        IndexedScratch::for_slot(152, 64, 1).unwrap()
    }

    #[test]
    fn normalizes_offsets_for_the_converter() {
        let layout = IndirectConstants::new((8, 28), 16, 2, Some((4, 8)), scratch()).unwrap();
        assert_eq!(layout.source_word, 2);
        assert_eq!(layout.stride_words, 4);
        assert_eq!(layout.count_word, 1);
        assert_eq!(layout.capacity, 2);
        assert_eq!(std::mem::size_of::<IndirectConstants>(), 5 * 4);
    }

    #[test]
    fn rejects_truncation_misalignment_and_overflow() {
        assert!(IndirectConstants::new((8, 27), 16, 2, None, scratch()).is_none());
        assert!(IndirectConstants::new((1, 28), 16, 2, None, scratch()).is_none());
        assert!(IndirectConstants::new((8, 28), 10, 2, None, scratch()).is_none());
        assert!(IndirectConstants::new((8, 28), 16, 2, Some((4, 7)), scratch()).is_none());
        assert!(IndirectConstants::new((u64::MAX - 3, u64::MAX), 16, 2, None, scratch()).is_none());
    }
}
