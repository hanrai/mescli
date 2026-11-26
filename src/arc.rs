//! ARC 目录表：对齐 elfExplorer `FileManager::decodeFilenames`。
//!
//! 布局（小端）：
//! - `u32` 文件数 `count`
//! - `count` 个 20 字节项：`filename[12]` + `size` + `offset`
//!
//! XOR（按 dword）：
//! - 文件名 3×`u32`：`^ 0x55555555`
//! - size：`^ 0xAA55AA55`
//! - offset：`^ 0x55AA55AA`

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

use anyhow::Context;
use byteorder::{LittleEndian, ReadBytesExt};
use globset::{GlobBuilder, GlobMatcher};

const ENTRY_SIZE: usize = 20;
const XOR_NAME: u32 = 0x5555_5555;
const XOR_SIZE: u32 = 0xAA55_AA55;
const XOR_OFFSET: u32 = 0x55AA_55AA;

/// 一条 ARC 目录项。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArcEntry {
    pub name: String,
    pub size: u32,
    pub offset: u32,
}

/// 从 ARC 文件路径读取完整目录表。
pub fn read_entries(path: &Path) -> anyhow::Result<Vec<ArcEntry>> {
    let mut file = File::open(path)?;
    read_entries_from(&mut file)
}

/// 从已打开的可读流解析目录表（便于测试）。
pub fn read_entries_from<R: Read>(reader: &mut R) -> anyhow::Result<Vec<ArcEntry>> {
    let count_raw = reader
        .read_u32::<LittleEndian>()
        .context("failed to read ARC file count")?;
    let count:usize = count_raw.try_into()
        .context("ARC file count is too large")?;
    if count == 0 {
        anyhow::bail!("ARC file count is 0");
    }
    let table_len = count
        .checked_mul(ENTRY_SIZE)
        .context("ARC table size overflow")?;
    let mut table = vec![0u8; table_len];
    reader.read_exact(&mut table)?;
    table
        .chunks_exact(ENTRY_SIZE)
        .map(decode_entry)
        .collect()
}

fn decode_entry(raw: &[u8]) -> anyhow::Result<ArcEntry> {
    anyhow::ensure!(
        raw.len() == ENTRY_SIZE,
        "ARC entry must be {ENTRY_SIZE} bytes, got {}",
        raw.len()
    );

    let mut name_bytes = [0u8; 12];

    raw[..12]
        .chunks_exact(4)
        .zip(name_bytes.chunks_exact_mut(4))
        .for_each(|(src, dst)| {
            let word = decode_u32(src, XOR_NAME);
            dst.copy_from_slice(&word.to_le_bytes());
        });

    Ok(ArcEntry {
        name: cstr_lossy(&name_bytes),
        size: decode_u32(&raw[12..16], XOR_SIZE),
        offset: decode_u32(&raw[16..20], XOR_OFFSET),
    })
}

fn decode_u32(raw: &[u8], key: u32) -> u32 {
    u32::from_le_bytes(raw.try_into().unwrap()) ^ key
}

/// 12 字节槽：以 `\0` 截断；非 UTF-8 用 lossy（日后可换 Shift-JIS）。
fn cstr_lossy(bytes: &[u8; 12]) -> String {
    let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
    String::from_utf8_lossy(&bytes[..end]).into_owned()
}

/// 按名查找（大小写不敏感）。
pub fn find_entry<'a>(entries: &'a [ArcEntry], name: &str) -> Option<&'a ArcEntry> {
    entries
        .iter()
        .find(|e| e.name.eq_ignore_ascii_case(name))
}

/// 按目录项读出压缩块；校验 offset+size 不越出文件。
pub fn read_raw(path: &Path, entry: &ArcEntry) -> anyhow::Result<Vec<u8>> {
    let mut file = File::open(path)?;
    let file_len = file.metadata()?.len();
    let offset = u64::from(entry.offset);
    let size = u64::from(entry.size);
    let end = offset
        .checked_add(size)
        .context("ARC entry offset+size overflow")?;
    anyhow::ensure!(
        end <= file_len,
        "ARC entry `{}` range 0x{offset:X}+0x{size:X} exceeds file size 0x{file_len:X}",
        entry.name
    );
    file.seek(SeekFrom::Start(offset))?;
    let mut buf = vec![0u8; entry.size as usize];
    file.read_exact(&mut buf)
        .with_context(|| format!("failed to read ARC entry `{}`", entry.name))?;
    Ok(buf)
}

/// 编译名称过滤 glob（大小写不敏感；标准 Unix glob：`*` `?` `**` `{a,b}` `[…]`）。
pub fn compile_name_filter(pattern: &str) -> anyhow::Result<GlobMatcher> {
    Ok(GlobBuilder::new(pattern)
        .case_insensitive(true)
        .build()
        .with_context(|| format!("invalid filter pattern `{pattern}`"))?
        .compile_matcher())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn decode_one_synthetic_entry() {
        // name "A.MES\0..." → 3 dwords, then size/offset with XOR applied (as on disk).
        let mut name = [0u8; 12];
        name[..5].copy_from_slice(b"A.MES");
        let size: u32 = 100;
        let offset: u32 = 0x1000;

        let mut raw = [0u8; 20];
        for j in 0..3 {
            let word = u32::from_le_bytes(name[j * 4..j * 4 + 4].try_into().unwrap()) ^ XOR_NAME;
            raw[j * 4..j * 4 + 4].copy_from_slice(&word.to_le_bytes());
        }
        raw[12..16].copy_from_slice(&(size ^ XOR_SIZE).to_le_bytes());
        raw[16..20].copy_from_slice(&(offset ^ XOR_OFFSET).to_le_bytes());

        let mut blob = Vec::new();
        blob.extend_from_slice(&1u32.to_le_bytes());
        blob.extend_from_slice(&raw);

        let entries = read_entries_from(&mut Cursor::new(blob)).unwrap();
        assert_eq!(
            entries,
            vec![ArcEntry {
                name: "A.MES".into(),
                size: 100,
                offset: 0x1000,
            }]
        );
    }

    #[test]
    fn glob_star() {
        let mes = compile_name_filter("*.MES").unwrap();
        assert!(mes.is_match("FOO.MES"));
        assert!(mes.is_match("foo.mes"));
        assert!(!mes.is_match("FOO.BMP"));
        assert!(compile_name_filter("*").unwrap().is_match("ABC"));
    }

    #[test]
    fn find_entry_case_insensitive() {
        let entries = vec![ArcEntry {
            name: "Foo.MES".into(),
            size: 1,
            offset: 2,
        }];
        assert_eq!(find_entry(&entries, "foo.mes").unwrap().name, "Foo.MES");
        assert!(find_entry(&entries, "bar.mes").is_none());
    }
}
