use ie_core::{ResRef, ResolvedStrRef, StrRef, StrRefResolver};
use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct RawDecoded<T> {
    pub raw: T,
    pub decoded: Option<String>,
}

#[derive(Debug, Clone)]
pub(crate) enum BinaryError {
    UnexpectedEof(String),
    InvalidField(String),
}

pub(crate) fn slice_range<'a>(
    bytes: &'a [u8],
    offset: usize,
    length: usize,
    label: &str,
) -> Result<&'a [u8], BinaryError> {
    let end = offset
        .checked_add(length)
        .ok_or_else(|| BinaryError::InvalidField(format!("{label} offset overflow at {offset}")))?;
    bytes
        .get(offset..end)
        .ok_or_else(|| BinaryError::UnexpectedEof(format!("missing {label} at {offset}")))
}

pub(crate) fn parse_u8(bytes: &[u8], offset: usize) -> Result<u8, BinaryError> {
    bytes
        .get(offset)
        .copied()
        .ok_or_else(|| BinaryError::UnexpectedEof(format!("unable to read u8 at {offset}")))
}

pub(crate) fn parse_i8(bytes: &[u8], offset: usize) -> Result<i8, BinaryError> {
    parse_u8(bytes, offset).map(|value| value as i8)
}

pub(crate) fn parse_u16(bytes: &[u8], offset: usize) -> Result<u16, BinaryError> {
    let raw = slice_range(bytes, offset, 2, "u16")?;
    Ok(u16::from_le_bytes([raw[0], raw[1]]))
}

pub(crate) fn parse_i16(bytes: &[u8], offset: usize) -> Result<i16, BinaryError> {
    let raw = slice_range(bytes, offset, 2, "i16")?;
    Ok(i16::from_le_bytes([raw[0], raw[1]]))
}

pub(crate) fn parse_u32(bytes: &[u8], offset: usize) -> Result<u32, BinaryError> {
    let raw = slice_range(bytes, offset, 4, "u32")?;
    Ok(u32::from_le_bytes([raw[0], raw[1], raw[2], raw[3]]))
}

pub(crate) fn parse_i32(bytes: &[u8], offset: usize) -> Result<i32, BinaryError> {
    let raw = slice_range(bytes, offset, 4, "i32")?;
    Ok(i32::from_le_bytes([raw[0], raw[1], raw[2], raw[3]]))
}

pub(crate) fn parse_f64(bytes: &[u8], offset: usize) -> Result<f64, BinaryError> {
    let raw = slice_range(bytes, offset, 8, "f64")?;
    Ok(f64::from_le_bytes([
        raw[0], raw[1], raw[2], raw[3], raw[4], raw[5], raw[6], raw[7],
    ]))
}

pub(crate) fn parse_ascii_string(
    bytes: &[u8],
    offset: usize,
    length: usize,
) -> Result<String, BinaryError> {
    let raw = slice_range(bytes, offset, length, "ascii string")?;
    Ok(String::from_utf8_lossy(raw).to_string())
}

pub(crate) fn parse_nul_terminated_string(bytes: &[u8]) -> String {
    let end = bytes
        .iter()
        .position(|&byte| byte == 0)
        .unwrap_or(bytes.len());
    String::from_utf8_lossy(&bytes[..end]).trim().to_string()
}

pub(crate) fn parse_char_array(
    bytes: &[u8],
    offset: usize,
    length: usize,
) -> Result<String, BinaryError> {
    let raw = slice_range(bytes, offset, length, "char array")?;
    Ok(parse_nul_terminated_string(raw))
}

pub(crate) fn parse_resref_option(
    bytes: &[u8],
    offset: usize,
    length: usize,
) -> Result<Option<ResRef>, BinaryError> {
    let raw = slice_range(bytes, offset, length, "resref")?;
    let end = raw.iter().position(|&byte| byte == 0).unwrap_or(raw.len());
    let value = String::from_utf8_lossy(&raw[..end])
        .trim()
        .to_ascii_uppercase();
    if value.is_empty() {
        Ok(None)
    } else {
        ResRef::new(value)
            .map(Some)
            .map_err(|err| BinaryError::InvalidField(err.to_string()))
    }
}

pub(crate) fn resolve_strref_value(
    raw: u32,
    resolver: Option<&dyn StrRefResolver>,
) -> ResolvedStrRef {
    let text = if raw == u32::MAX {
        None
    } else {
        resolver.and_then(|resolver| resolver.resolve_strref(StrRef(raw)))
    };
    ResolvedStrRef {
        strref: StrRef(raw),
        text,
    }
}

pub(crate) fn parse_strref(
    bytes: &[u8],
    offset: usize,
    resolver: Option<&dyn StrRefResolver>,
) -> Result<ResolvedStrRef, BinaryError> {
    let raw = parse_u32(bytes, offset)?;
    Ok(resolve_strref_value(raw, resolver))
}

pub(crate) fn parse_table<T, E: From<BinaryError>, F>(
    bytes: &[u8],
    offset: u32,
    count: u32,
    record_size: usize,
    format_label: &str,
    mut parser: F,
) -> Result<Vec<T>, E>
where
    F: FnMut(&[u8], usize, usize) -> Result<T, E>,
{
    if count == 0 {
        return Ok(Vec::new());
    }

    let start = offset as usize;
    let total_size = (count as usize).checked_mul(record_size).ok_or_else(|| {
        BinaryError::InvalidField("table count and record size overflow".to_string())
    })?;
    let end = start
        .checked_add(total_size)
        .ok_or_else(|| BinaryError::InvalidField("table offset and size overflow".to_string()))?;

    if end > bytes.len() {
        return Err(BinaryError::UnexpectedEof(format!(
            "table at {} with {} records of {} bytes exceeds {} length {}",
            offset,
            count,
            record_size,
            format_label,
            bytes.len()
        ))
        .into());
    }

    let mut rows = Vec::with_capacity(count as usize);
    for index in 0..count as usize {
        let position = start + index * record_size;
        rows.push(parser(bytes, position, index)?);
    }
    Ok(rows)
}

pub(crate) fn decode_bits(value: u32, mapping: &[(u32, &str)]) -> Vec<String> {
    mapping
        .iter()
        .filter_map(|(bit, label)| (value & bit != 0).then_some((*label).to_string()))
        .collect()
}

/// Describe a signature mismatch in terms of what was expected and what the file
/// actually starts with.
///
/// A bare "missing X signature" cannot distinguish the two cases a user hits in
/// practice: asking for the wrong resource type, and a shipped file whose
/// signature is corrupt. IWDEE's `#BONECIR.SPL`, for instance, starts with
/// `SPL\x03` — one byte off, with an otherwise coherent spell behind it.
pub(crate) fn signature_mismatch(label: &str, expected: &[u8], found: &[u8]) -> String {
    format!(
        "missing {label} signature: expected {}, found {}",
        printable_signature(expected),
        printable_signature(found)
    )
}

fn printable_signature(bytes: &[u8]) -> String {
    let rendered = bytes
        .iter()
        .map(|byte| {
            if byte.is_ascii_graphic() || *byte == b' ' {
                (*byte as char).to_string()
            } else {
                format!("\\x{byte:02X}")
            }
        })
        .collect::<String>();
    format!("\"{rendered}\"")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signature_mismatch_renders_non_printable_bytes_as_escapes() {
        let message = signature_mismatch("SPL", b"SPL ", &[b'S', b'P', b'L', 0x03]);
        assert_eq!(
            message,
            "missing SPL signature: expected \"SPL \", found \"SPL\\x03\""
        );
    }

    #[test]
    fn signature_mismatch_keeps_printable_signatures_readable() {
        let message = signature_mismatch("AREA", b"AREA", b"ITM ");
        assert_eq!(
            message,
            "missing AREA signature: expected \"AREA\", found \"ITM \""
        );
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct RawDecodedFlags<T = u32> {
    pub raw: T,
    pub decoded: Vec<String>,
}
