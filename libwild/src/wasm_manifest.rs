use crate::bail;
use crate::error::Result;

/// Custom-section name carrying the placement manifest.
pub(crate) const MANIFEST_SECTION_NAME: &str = "wasm-bios.manifest";

const MAGIC: &[u8; 4] = b"WBMF";
const VERSION: u16 = 2;
const HEADER_SIZE: usize = 12;
const ENTRY_SIZE: usize = 48;

pub(crate) const KIND_COPY: u8 = 0;
pub(crate) const KIND_ZERO: u8 = 1;
pub(crate) const KIND_RESERVE: u8 = 2;

pub(crate) const FLAG_INIT: u8 = 1 << 0;
pub(crate) const FLAG_PERCPU_TEMPLATE: u8 = 1 << 1;
pub(crate) const FLAG_READONLY: u8 = 1 << 2;
pub(crate) const FLAG_RESERVED: u8 = 1 << 3;
pub(crate) const KNOWN_FLAGS: u8 = FLAG_INIT | FLAG_PERCPU_TEMPLATE | FLAG_READONLY | FLAG_RESERVED;

/// Sentinel data-segment index for entries without a copy source.
pub(crate) const NO_DATA_SEGMENT: u32 = u32::MAX;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ManifestEntry {
    pub(crate) vma: u64,
    pub(crate) lma: u64,
    pub(crate) size: u64,
    pub(crate) align: u64,
    pub(crate) data_offset: u64,
    pub(crate) data_segment: u32,
    pub(crate) kind: u8,
    pub(crate) flags: u8,
}

pub(crate) fn encode(entries: &[ManifestEntry]) -> Result<Vec<u8>> {
    let count = u32::try_from(entries.len()).ok();
    let Some(count) = count else {
        bail!("Wasm manifest has too many entries");
    };
    if entries.iter().any(|entry| {
        entry.align == 0
            || !entry.align.is_power_of_two()
            || entry.kind > KIND_RESERVE
            || entry.flags & !KNOWN_FLAGS != 0
            || (entry.kind == KIND_COPY && entry.data_segment == NO_DATA_SEGMENT)
            || (matches!(entry.kind, KIND_ZERO | KIND_RESERVE)
                && (entry.data_segment != NO_DATA_SEGMENT || entry.data_offset != 0))
    }) {
        bail!("Wasm manifest entry has invalid alignment, kind or flags");
    }

    let mut out = Vec::with_capacity(HEADER_SIZE + entries.len() * ENTRY_SIZE);
    out.extend_from_slice(MAGIC);
    out.extend_from_slice(&VERSION.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&count.to_le_bytes());
    for entry in entries {
        out.extend_from_slice(&entry.vma.to_le_bytes());
        out.extend_from_slice(&entry.lma.to_le_bytes());
        out.extend_from_slice(&entry.size.to_le_bytes());
        out.extend_from_slice(&entry.align.to_le_bytes());
        out.extend_from_slice(&entry.data_offset.to_le_bytes());
        out.extend_from_slice(&entry.data_segment.to_le_bytes());
        out.push(entry.kind);
        out.push(entry.flags);
        out.extend_from_slice(&0u16.to_le_bytes());
    }
    debug_assert_eq!(out.len(), HEADER_SIZE + entries.len() * ENTRY_SIZE);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodes_golden_manifest() {
        let entries = [
            ManifestEntry {
                vma: 0x1040,
                lma: 0x2040,
                size: 4,
                align: 4,
                data_offset: 4,
                data_segment: 0,
                kind: KIND_COPY,
                flags: 0,
            },
            ManifestEntry {
                vma: 0x3000,
                lma: 0x3000,
                size: 16,
                align: 8,
                data_offset: 0,
                data_segment: NO_DATA_SEGMENT,
                kind: KIND_ZERO,
                flags: 0,
            },
        ];
        let encoded = encode(&entries).unwrap();
        assert_eq!(
            encoded,
            [
                0x57, 0x42, 0x4d, 0x46, 0x02, 0x00, 0x00, 0x00, 0x02, 0x00, 0x00,
                0x00, // header
                0x40, 0x10, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, // vma
                0x40, 0x20, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, // lma
                0x04, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, // size
                0x04, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, // align
                0x04, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, // data_offset
                0x00, 0x00, 0x00, 0x00, // data_segment
                0x00, 0x00, 0x00, 0x00, // kind, flags, reserved
                0x00, 0x30, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, // vma
                0x00, 0x30, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, // lma
                0x10, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, // size
                0x08, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, // align
                0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, // data_offset
                0xff, 0xff, 0xff, 0xff, // data_segment
                0x01, 0x00, 0x00, 0x00, // kind, flags, reserved
            ]
        );
    }

    #[test]
    fn rejects_invalid_alignment_and_kind() {
        let mut entry = ManifestEntry {
            vma: 0,
            lma: 0,
            size: 1,
            align: 0,
            data_offset: 0,
            data_segment: NO_DATA_SEGMENT,
            kind: KIND_ZERO,
            flags: 0,
        };
        assert!(encode(&[entry]).is_err());
        entry.align = 3;
        assert!(encode(&[entry]).is_err());
        entry.align = 1;
        entry.kind = 3;
        assert!(encode(&[entry]).is_err());
        entry.kind = KIND_ZERO;
        entry.flags = 0x80;
        assert!(encode(&[entry]).is_err());
    }
}
