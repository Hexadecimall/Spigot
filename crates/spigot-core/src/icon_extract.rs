use crate::config::cache_dir;
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

/// Extract the primary high-resolution icon from a Windows PE (.exe) file
/// and cache it under `~/.spigot/cache/icons/`. Supports embedded PNG icons
/// and falls back to wrapping 32-bit DIB icons as standard `.ico` files.
pub fn extract_exe_icon(exe_path: &Path) -> Option<PathBuf> {
    let meta = fs::metadata(exe_path).ok()?;
    let stem = exe_path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("app")
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' })
        .collect::<String>();
    let key = format!("{stem}-{}", meta.len());

    let icons_dir = cache_dir().ok()?.join("icons");
    let _ = fs::create_dir_all(&icons_dir);
    let cached_png = icons_dir.join(format!("{key}.png"));
    if cached_png.is_file() {
        return Some(cached_png);
    }
    let cached_ico = icons_dir.join(format!("{key}.ico"));
    if cached_ico.is_file() {
        return Some(cached_ico);
    }

    let data = fs::read(exe_path).ok()?;
    let (blob, is_png) = extract_best_icon_blob(&data)?;

    if is_png {
        fs::write(&cached_png, blob).ok()?;
        Some(cached_png)
    } else {
        let ico = wrap_dib_as_ico(blob)?;
        fs::write(&cached_ico, ico).ok()?;
        Some(cached_ico)
    }
}

fn read_u16(data: &[u8], off: usize) -> Option<u16> {
    let b = data.get(off..off + 2)?;
    Some(u16::from_le_bytes([b[0], b[1]]))
}

fn read_u32(data: &[u8], off: usize) -> Option<u32> {
    let b = data.get(off..off + 4)?;
    Some(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

fn read_dir_entries(rsrc: &[u8], dir_off: usize) -> Option<Vec<(u32, u32)>> {
    let n_named = read_u16(rsrc, dir_off + 12)? as usize;
    let n_id = read_u16(rsrc, dir_off + 14)? as usize;
    let total = n_named + n_id;
    let mut out = Vec::with_capacity(total);
    for i in 0..total {
        let base = dir_off + 16 + i * 8;
        let id = read_u32(rsrc, base)?;
        let off = read_u32(rsrc, base + 4)?;
        out.push((id, off));
    }
    Some(out)
}

fn read_first_leaf<'a>(
    data: &'a [u8],
    rsrc: &[u8],
    rva_base: u32,
    raw_base: usize,
    sub_off: usize,
) -> Option<&'a [u8]> {
    let entries = read_dir_entries(rsrc, sub_off)?;
    for (_, loff) in entries {
        if (loff & 0x8000_0000) == 0 {
            let entry_off = loff as usize;
            let drva = read_u32(rsrc, entry_off)?;
            let dsz = read_u32(rsrc, entry_off + 4)? as usize;
            let file_off = raw_base.checked_add(drva.checked_sub(rva_base)? as usize)?;
            return data.get(file_off..file_off.checked_add(dsz)?);
        }
    }
    None
}

fn extract_best_icon_blob(data: &[u8]) -> Option<(&[u8], bool)> {
    if data.get(0..2)? != b"MZ" {
        return None;
    }
    let pe_off = read_u32(data, 0x3C)? as usize;
    if data.get(pe_off..pe_off + 4)? != b"PE\0\0" {
        return None;
    }
    let num_sec = read_u16(data, pe_off + 6)? as usize;
    let opt_sz = read_u16(data, pe_off + 20)? as usize;
    let sec_off = pe_off + 24 + opt_sz;

    let mut rsrc_loc: Option<(u32, usize, usize)> = None;
    for i in 0..num_sec {
        let off = sec_off + i * 40;
        let name = data.get(off..off + 8)?;
        if name.starts_with(b".rsrc") {
            let vaddr = read_u32(data, off + 12)?;
            let rsz = read_u32(data, off + 16)? as usize;
            let rptr = read_u32(data, off + 20)? as usize;
            rsrc_loc = Some((vaddr, rptr, rsz));
            break;
        }
    }
    let (rva_base, raw_base, raw_size) = rsrc_loc?;
    let rsrc = data.get(raw_base..raw_base.checked_add(raw_size)?)?;

    let mut rt_icons: HashMap<u32, &[u8]> = HashMap::new();
    let mut primary_group_ids: Vec<u32> = Vec::new();

    for (type_id, type_off) in read_dir_entries(rsrc, 0)? {
        if (type_off & 0x8000_0000) == 0 {
            continue;
        }
        let sub = (type_off & 0x7FFF_FFFF) as usize;
        if type_id == 3 {
            // RT_ICON
            for (icon_id, icon_off) in read_dir_entries(rsrc, sub)? {
                if (icon_off & 0x8000_0000) != 0 {
                    if let Some(blob) =
                        read_first_leaf(data, rsrc, rva_base, raw_base, (icon_off & 0x7FFF_FFFF) as usize)
                    {
                        rt_icons.insert(icon_id, blob);
                    }
                }
            }
        } else if type_id == 14 && primary_group_ids.is_empty() {
            // RT_GROUP_ICON — grab the very first icon group (the app's main Explorer icon)
            if let Some((_, grp_off)) = read_dir_entries(rsrc, sub)?.into_iter().next() {
                if (grp_off & 0x8000_0000) != 0 {
                    if let Some(grp_blob) =
                        read_first_leaf(data, rsrc, rva_base, raw_base, (grp_off & 0x7FFF_FFFF) as usize)
                    {
                        if let Some(count) = read_u16(grp_blob, 4) {
                            for i in 0..count as usize {
                                let e_off = 6 + i * 14;
                                if let Some(icon_id) = read_u16(grp_blob, e_off + 12) {
                                    primary_group_ids.push(icon_id as u32);
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    let candidates: Vec<&[u8]> = if !primary_group_ids.is_empty() {
        let mut v: Vec<&[u8]> = primary_group_ids
            .iter()
            .filter_map(|id| rt_icons.get(id).copied())
            .collect();
        if v.is_empty() {
            v = rt_icons.values().copied().collect();
        }
        v
    } else {
        rt_icons.values().copied().collect()
    };

    // Prefer largest embedded PNG (256x256 / 512x512)
    let mut best_png: Option<(&[u8], u32)> = None;
    let mut best_dib: Option<(&[u8], u32)> = None;

    for blob in candidates {
        if blob.len() >= 24 && blob.starts_with(b"\x89PNG\r\n\x1a\n") {
            let w = u32::from_be_bytes([blob[16], blob[17], blob[18], blob[19]]);
            let h = u32::from_be_bytes([blob[20], blob[21], blob[22], blob[23]]);
            if w > 0 && w <= 1024 && h > 0 && h <= 1024 {
                let score = w.min(h);
                if best_png.map(|(_, s)| score > s).unwrap_or(true) {
                    best_png = Some((blob, score));
                }
            }
        } else if blob.len() >= 40 {
            let hdr_sz = read_u32(blob, 0).unwrap_or(0);
            let w = read_u32(blob, 4).unwrap_or(0);
            let bpp = read_u16(blob, 14).unwrap_or(0) as u32;
            if hdr_sz == 40 && w > 0 && w <= 512 && bpp >= 24 {
                let score = w * 100 + bpp;
                if best_dib.map(|(_, s)| score > s).unwrap_or(true) {
                    best_dib = Some((blob, score));
                }
            }
        }
    }

    if let Some((png, _)) = best_png {
        return Some((png, true));
    }
    if let Some((dib, _)) = best_dib {
        return Some((dib, false));
    }
    None
}

fn wrap_dib_as_ico(dib: &[u8]) -> Option<Vec<u8>> {
    if dib.len() < 40 {
        return None;
    }
    let w = read_u32(dib, 4)?;
    let h2 = read_u32(dib, 8)?;
    let h = h2 / 2;
    let bpp = read_u16(dib, 14)?;
    let w_byte = if w >= 256 { 0 } else { w as u8 };
    let h_byte = if h >= 256 { 0 } else { h as u8 };

    let mut out = Vec::with_capacity(22 + dib.len());
    // ICONDIR
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    // ICONDIRENTRY
    out.push(w_byte);
    out.push(h_byte);
    out.push(0);
    out.push(0);
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&bpp.to_le_bytes());
    out.extend_from_slice(&(dib.len() as u32).to_le_bytes());
    out.extend_from_slice(&22u32.to_le_bytes());
    out.extend_from_slice(dib);
    Some(out)
}
