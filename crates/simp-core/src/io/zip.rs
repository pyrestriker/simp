//! Minimal stored (uncompressed) ZIP container for painted `.simp` files.
//!
//! Only method 0 (store) is written and read, so no compression crate is
//! needed. Entry names are UTF-8. CRC-32 is checked on read.

use std::collections::HashMap;
use std::io::Write;
#[cfg(test)]
use std::path::Path;

const LOCAL_SIG: u32 = 0x0403_4b50;
const CENTRAL_SIG: u32 = 0x0201_4b50;
const END_SIG: u32 = 0x0605_4b50;
const FLAG_UTF8: u16 = 0x0800;

fn crc32(bytes: &[u8]) -> u32 {
    let mut table = [0u32; 256];
    for (index, slot) in table.iter_mut().enumerate() {
        let mut value = index as u32;
        for _ in 0..8 {
            value = if value & 1 != 0 {
                0xEDB8_8320 ^ (value >> 1)
            } else {
                value >> 1
            };
        }
        *slot = value;
    }
    let mut crc = 0xFFFF_FFFFu32;
    for byte in bytes {
        crc = table[((crc ^ *byte as u32) & 0xFF) as usize] ^ (crc >> 8);
    }
    !crc
}

fn push_u16(out: &mut Vec<u8>, value: u16) {
    out.extend_from_slice(&value.to_le_bytes());
}

fn push_u32(out: &mut Vec<u8>, value: u32) {
    out.extend_from_slice(&value.to_le_bytes());
}

fn read_u16(data: &[u8], at: usize) -> Result<u16, String> {
    let bytes = data
        .get(at..at + 2)
        .ok_or_else(|| "the zip file ends in the middle of a field".to_string())?;
    Ok(u16::from_le_bytes([bytes[0], bytes[1]]))
}

fn read_u32(data: &[u8], at: usize) -> Result<u32, String> {
    let bytes = data
        .get(at..at + 4)
        .ok_or_else(|| "the zip file ends in the middle of a field".to_string())?;
    Ok(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
}

/// Writes a stored ZIP archive directly to a writer. Each entry goes to the
/// writer as it is added, so the archive does not have to be built in memory.
pub struct Writer<W: Write> {
    out: W,
    central: Vec<u8>,
    entries: u16,
    written: u32,
}

impl<W: Write> Writer<W> {
    pub fn new(out: W) -> Self {
        Self {
            out,
            central: Vec::new(),
            entries: 0,
            written: 0,
        }
    }

    fn invalid(message: &str) -> std::io::Error {
        std::io::Error::new(std::io::ErrorKind::InvalidInput, message)
    }

    /// Add one uncompressed entry. The data is copied into the archive once
    /// and is not kept after the call.
    pub fn add_entry(&mut self, name: &str, data: &[u8]) -> std::io::Result<()> {
        let name_bytes = name.as_bytes();
        if name_bytes.len() > u16::MAX as usize {
            return Err(Self::invalid("zip entry name is too long"));
        }
        if self.entries == u16::MAX {
            return Err(Self::invalid("zip file has too many entries"));
        }
        let len = u32::try_from(data.len()).map_err(|_| Self::invalid("zip entry is too large"))?;
        let offset = self.written;
        let entry_end = offset as u64 + 30 + name_bytes.len() as u64 + len as u64;
        if entry_end > u32::MAX as u64 {
            return Err(Self::invalid("zip file is too large"));
        }
        self.written = entry_end as u32;
        let crc = crc32(data);
        let mut local = Vec::with_capacity(30 + name_bytes.len());
        push_u32(&mut local, LOCAL_SIG);
        push_u16(&mut local, 20);
        push_u16(&mut local, FLAG_UTF8);
        push_u16(&mut local, 0);
        push_u16(&mut local, 0);
        push_u16(&mut local, 0);
        push_u32(&mut local, crc);
        push_u32(&mut local, len);
        push_u32(&mut local, len);
        push_u16(&mut local, name_bytes.len() as u16);
        push_u16(&mut local, 0);
        local.extend_from_slice(name_bytes);
        self.out.write_all(&local)?;
        self.out.write_all(data)?;

        push_u32(&mut self.central, CENTRAL_SIG);
        push_u16(&mut self.central, 20);
        push_u16(&mut self.central, 20);
        push_u16(&mut self.central, FLAG_UTF8);
        push_u16(&mut self.central, 0);
        push_u16(&mut self.central, 0);
        push_u16(&mut self.central, 0);
        push_u32(&mut self.central, crc);
        push_u32(&mut self.central, len);
        push_u32(&mut self.central, len);
        push_u16(&mut self.central, name_bytes.len() as u16);
        push_u16(&mut self.central, 0);
        push_u16(&mut self.central, 0);
        push_u16(&mut self.central, 0);
        push_u16(&mut self.central, 0);
        push_u32(&mut self.central, 0);
        push_u32(&mut self.central, offset);
        self.central.extend_from_slice(name_bytes);
        self.entries += 1;
        Ok(())
    }

    /// Write the central directory and end record, flush `out` and return it.
    pub fn finish(mut self) -> std::io::Result<W> {
        let central_offset = self.written;
        let central_size = u32::try_from(self.central.len())
            .map_err(|_| Self::invalid("zip central directory is too large"))?;
        self.out.write_all(&self.central)?;
        let mut end = Vec::with_capacity(22);
        push_u32(&mut end, END_SIG);
        push_u16(&mut end, 0);
        push_u16(&mut end, 0);
        push_u16(&mut end, self.entries);
        push_u16(&mut end, self.entries);
        push_u32(&mut end, central_size);
        push_u32(&mut end, central_offset);
        push_u16(&mut end, 0);
        self.out.write_all(&end)?;
        self.out.flush()?;
        Ok(self.out)
    }
}

/// Encode entries as a stored ZIP file in memory.
#[cfg(test)]
pub fn store_bytes(entries: &[(String, Vec<u8>)]) -> Result<Vec<u8>, String> {
    let mut writer = Writer::new(Vec::new());
    for (name, data) in entries {
        writer
            .add_entry(name, data)
            .map_err(|error| error.to_string())?;
    }
    writer.finish().map_err(|error| error.to_string())
}

/// Write entries as a stored ZIP file.
#[cfg(test)]
fn write_store(path: &Path, entries: &[(String, Vec<u8>)]) -> Result<(), String> {
    let file = std::fs::File::create(path).map_err(|error| error.to_string())?;
    let mut writer = Writer::new(file);
    for (name, data) in entries {
        writer
            .add_entry(name, data)
            .map_err(|error| error.to_string())?;
    }
    writer
        .finish()
        .map(|_| ())
        .map_err(|error| error.to_string())
}

/// Read a stored ZIP file into a name-to-bytes map.
pub fn read_store(data: &[u8]) -> Result<HashMap<String, Vec<u8>>, String> {
    if data.len() < 22 {
        return Err("the zip file is too short".into());
    }
    let search_start = data.len().saturating_sub(22 + 65535);
    let mut end = None;
    for at in (search_start..=data.len() - 22).rev() {
        if read_u32(data, at)? == END_SIG {
            end = Some(at);
            break;
        }
    }
    let end = end.ok_or_else(|| "the zip file has no end record".to_string())?;
    let count = read_u16(data, end + 10)? as usize;
    let central_size = read_u32(data, end + 12)? as usize;
    let central_offset = read_u32(data, end + 16)? as usize;
    let central_end = central_offset
        .checked_add(central_size)
        .filter(|end| *end <= data.len())
        .ok_or_else(|| "the zip central directory runs past the end".to_string())?;
    let mut entries = HashMap::new();
    let mut at = central_offset;
    for _ in 0..count {
        if at + 46 > central_end {
            return Err("the zip central directory is cut short".into());
        }
        if read_u32(data, at)? != CENTRAL_SIG {
            return Err("bad zip central directory entry".into());
        }
        let method = read_u16(data, at + 10)?;
        let crc = read_u32(data, at + 16)?;
        let compressed = read_u32(data, at + 20)? as usize;
        let uncompressed = read_u32(data, at + 24)? as usize;
        let name_len = read_u16(data, at + 28)? as usize;
        let extra_len = read_u16(data, at + 30)? as usize;
        let comment_len = read_u16(data, at + 32)? as usize;
        let local_offset = read_u32(data, at + 42)? as usize;
        let name_start = at + 46;
        let name_end = name_start
            .checked_add(name_len)
            .filter(|end| *end <= central_end)
            .ok_or_else(|| "the zip entry name runs past the directory".to_string())?;
        let name = std::str::from_utf8(&data[name_start..name_end])
            .map_err(|_| "a zip entry name is not UTF-8".to_string())?
            .to_string();
        at = name_end + extra_len + comment_len;
        if method != 0 {
            return Err(format!(
                "zip entry {name} uses compression method {method}; only stored entries are supported"
            ));
        }
        if compressed != uncompressed {
            return Err(format!("zip entry {name} has mismatched sizes"));
        }
        if local_offset + 30 > data.len() || read_u32(data, local_offset)? != LOCAL_SIG {
            return Err(format!("zip entry {name} has a bad local header"));
        }
        let local_name_len = read_u16(data, local_offset + 26)? as usize;
        let local_extra_len = read_u16(data, local_offset + 28)? as usize;
        let data_start = local_offset + 30 + local_name_len + local_extra_len;
        let data_end = data_start
            .checked_add(uncompressed)
            .filter(|end| *end <= data.len())
            .ok_or_else(|| format!("zip entry {name} runs past the end"))?;
        let bytes = &data[data_start..data_end];
        if crc32(bytes) != crc {
            return Err(format!("zip entry {name} failed its CRC check"));
        }
        entries.insert(name, bytes.to_vec());
    }
    Ok(entries)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stored_zip_round_trips_and_checks_crc() {
        let dir = std::env::temp_dir().join(format!("simp-zip-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("test.zip");
        let entries = vec![
            ("doc.json".to_string(), b"{\"format\":\"simp\"}".to_vec()),
            ("tex/base/0.png".to_string(), vec![1u8, 2, 3, 4, 5]),
        ];
        write_store(&path, &entries).expect("write");
        let bytes = std::fs::read(&path).expect("read");
        assert_eq!(
            bytes,
            store_bytes(&entries).expect("in-memory zip"),
            "the streaming writer and the in-memory writer produce the same bytes"
        );
        let back = read_store(&bytes).expect("read zip");
        assert_eq!(
            back.get("doc.json").map(Vec::as_slice),
            Some(&b"{\"format\":\"simp\"}"[..])
        );
        assert_eq!(
            back.get("tex/base/0.png").map(Vec::as_slice),
            Some(&[1u8, 2, 3, 4, 5][..])
        );
        let mut corrupt = bytes.clone();
        let last = corrupt.len() - 30;
        corrupt[last] ^= 0xFF;
        assert!(read_store(&corrupt).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
