use std::fs::{self, File};
use std::io::Read;
use std::path::Path;

const MAX_CARTRIDGE_HASH_BYTES: u64 = 32 * 1024 * 1024;

// ---------------------------------------------------------------------------
// Pure Rust MD5 (RFC 1321) — zero extra Cargo dependencies
// ---------------------------------------------------------------------------

pub fn md5_hex(data: &[u8]) -> String {
    const S: [u32; 64] = [
        7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 5, 9, 14, 20, 5, 9, 14, 20, 5,
        9, 14, 20, 5, 9, 14, 20, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 6, 10,
        15, 21, 6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21,
    ];
    const K: [u32; 64] = [
        0xd76aa478, 0xe8c7b756, 0x242070db, 0xc1bdceee, 0xf57c0faf, 0x4787c62a, 0xa8304613,
        0xfd469501, 0x698098d8, 0x8b44f7af, 0xffff5bb1, 0x895cd7be, 0x6b901122, 0xfd987193,
        0xa679438e, 0x49b40821, 0xf61e2562, 0xc040b340, 0x265e5a51, 0xe9b6c7aa, 0xd62f105d,
        0x02441453, 0xd8a1e681, 0xe7d3fbc8, 0x21e1cde6, 0xc33707d6, 0xf4d50d87, 0x455a14ed,
        0xa9e3e905, 0xfcefa3f8, 0x676f02d9, 0x8d2a4c8a, 0xfffa3942, 0x8771f681, 0x6d9d6122,
        0xfde5380c, 0xa4beea44, 0x4bdecfa9, 0xf6bb4b60, 0xbebfbc70, 0x289b7ec6, 0xeaa127fa,
        0xd4ef3085, 0x04881d05, 0xd9d4d039, 0xe6db99e5, 0x1fa27cf8, 0xc4ac5665, 0xf4292244,
        0x432aff97, 0xab9423a7, 0xfc93a039, 0x655b59c3, 0x8f0ccc92, 0xffeff47d, 0x85845dd1,
        0x6fa87e4f, 0xfe2ce6e0, 0xa3014314, 0x4e0811a1, 0xf7537e82, 0xbd3af235, 0x2ad7d2bb,
        0xeb86d391,
    ];

    let orig_bit_len = (data.len() as u64).wrapping_mul(8);
    let mut msg = Vec::with_capacity(data.len() + 72);
    msg.extend_from_slice(data);
    msg.push(0x80);
    while (msg.len() % 64) != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&orig_bit_len.to_le_bytes());

    let mut a0: u32 = 0x67452301;
    let mut b0: u32 = 0xefcdab89;
    let mut c0: u32 = 0x98badcfe;
    let mut d0: u32 = 0x10325476;

    for chunk in msg.as_chunks::<64>().0 {
        let mut m = [0u32; 16];
        for (i, word) in m.iter_mut().enumerate() {
            let o = i * 4;
            *word = u32::from_le_bytes([chunk[o], chunk[o + 1], chunk[o + 2], chunk[o + 3]]);
        }

        let (mut a, mut b, mut c, mut d) = (a0, b0, c0, d0);
        for i in 0..64 {
            let (f, g) = match i {
                0..=15 => ((b & c) | ((!b) & d), i),
                16..=31 => ((d & b) | ((!d) & c), (5 * i + 1) % 16),
                32..=47 => (b ^ c ^ d, (3 * i + 5) % 16),
                _ => (c ^ (b | (!d)), (7 * i) % 16),
            };
            let temp = d;
            d = c;
            c = b;
            let sum = a.wrapping_add(f).wrapping_add(K[i]).wrapping_add(m[g]);
            b = b.wrapping_add(sum.rotate_left(S[i]));
            a = temp;
        }
        a0 = a0.wrapping_add(a);
        b0 = b0.wrapping_add(b);
        c0 = c0.wrapping_add(c);
        d0 = d0.wrapping_add(d);
    }

    let mut digest = [0u8; 16];
    digest[0..4].copy_from_slice(&a0.to_le_bytes());
    digest[4..8].copy_from_slice(&b0.to_le_bytes());
    digest[8..12].copy_from_slice(&c0.to_le_bytes());
    digest[12..16].copy_from_slice(&d0.to_le_bytes());
    hex::encode(digest)
}

/// Computes an rcheevos-compatible MD5 hash for cartridge ROM bytes (SNES, NES, GBA/GB, Mega Drive).
pub fn compute_rcheevos_bytes_hash(console_id: &str, bytes: &[u8]) -> Option<String> {
    if bytes.is_empty() {
        return None;
    }
    match console_id {
        // SNES: strip 512-byte SMC/SWC copier header when present
        "snes" => {
            let slice = if bytes.len() % 1024 == 512 && bytes.len() > 512 {
                &bytes[512..]
            } else {
                bytes
            };
            Some(md5_hex(slice))
        }
        // NES: strip 16-byte iNES header (`NES\x1A`) when present
        "nes" => {
            let slice = if bytes.len() > 16 && &bytes[0..4] == b"NES\x1a" {
                &bytes[16..]
            } else {
                bytes
            };
            Some(md5_hex(slice))
        }
        // GBA / GB / GBC / Mega Drive / SMS / GG: straight MD5 over ROM bytes
        "gba" | "megadrive" => Some(md5_hex(bytes)),
        _ => None,
    }
}

/// Computes an rcheevos-compatible hash from a local cartridge ROM file (transparently handling `.zip`).
pub fn compute_rcheevos_rom_hash(console_id: &str, rom_path: &Path) -> Option<String> {
    if !matches!(console_id, "snes" | "nes" | "gba" | "megadrive") {
        return None;
    }
    let meta = fs::metadata(rom_path).ok()?;
    if meta.len() == 0 || meta.len() > MAX_CARTRIDGE_HASH_BYTES {
        return None;
    }

    let ext = rom_path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase();

    if ext == "zip" {
        let f = File::open(rom_path).ok()?;
        let mut archive = zip::ZipArchive::new(f).ok()?;
        for i in 0..archive.len() {
            let mut entry = archive.by_index(i).ok()?;
            if entry.is_dir() || entry.size() > MAX_CARTRIDGE_HASH_BYTES {
                continue;
            }
            let name = entry.name().to_lowercase();
            if name.ends_with(".txt") || name.ends_with(".nfo") || name.ends_with(".png") {
                continue;
            }
            let mut buf =
                Vec::with_capacity((entry.size() as usize).min(MAX_CARTRIDGE_HASH_BYTES as usize));
            (&mut entry)
                .take(MAX_CARTRIDGE_HASH_BYTES.saturating_add(1))
                .read_to_end(&mut buf)
                .ok()?;
            if buf.len() as u64 > MAX_CARTRIDGE_HASH_BYTES {
                continue;
            }
            return compute_rcheevos_bytes_hash(console_id, &buf);
        }
        return None;
    }

    let bytes = fs::read(rom_path).ok()?;
    compute_rcheevos_bytes_hash(console_id, &bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Utc;

    #[test]
    fn test_md5_rfc1321_vectors() {
        assert_eq!(md5_hex(b""), "d41d8cd98f00b204e9800998ecf8427e");
        assert_eq!(md5_hex(b"abc"), "900150983cd24fb0d6963f7d28e17f72");
        assert_eq!(
            md5_hex(b"message digest"),
            "f96b697d7cb7938d525a2f31aaf161d0"
        );
    }

    #[test]
    fn test_rcheevos_header_stripping_for_snes_and_nes() {
        // SNES: 1024-byte ROM vs 512-byte SMC header + same 1024-byte ROM must yield identical hash
        let snes_body = vec![0x42u8; 1024];
        let mut snes_with_header = vec![0x00u8; 512];
        snes_with_header.extend_from_slice(&snes_body);
        assert_eq!(
            compute_rcheevos_bytes_hash("snes", &snes_body),
            compute_rcheevos_bytes_hash("snes", &snes_with_header)
        );

        // NES: iNES 16-byte header (`NES\x1A`) stripped
        let nes_body = vec![0x99u8; 256];
        let mut nes_with_header =
            b"NES\x1a\x02\x01\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00".to_vec();
        nes_with_header.extend_from_slice(&nes_body);
        assert_eq!(
            compute_rcheevos_bytes_hash("nes", &nes_body),
            compute_rcheevos_bytes_hash("nes", &nes_with_header)
        );
    }

    #[test]
    fn test_compute_rcheevos_rom_hash_from_zip() {
        use std::io::Write;
        let tmp = std::env::temp_dir().join(format!(
            "zl_ra_zip_hash_{}",
            Utc::now().timestamp_nanos_opt().unwrap_or(0)
        ));
        fs::create_dir_all(&tmp).unwrap();
        let zip_path = tmp.join("game.zip");
        let rom_bytes = vec![0x42u8; 1024];
        {
            let f = File::create(&zip_path).unwrap();
            let mut zw = zip::ZipWriter::new(f);
            let opts = zip::write::SimpleFileOptions::default();
            zw.start_file("readme.txt", opts).unwrap();
            zw.write_all(b"ignore me").unwrap();
            zw.start_file("game.sfc", opts).unwrap();
            zw.write_all(&rom_bytes).unwrap();
            zw.finish().unwrap();
        }
        assert_eq!(
            compute_rcheevos_rom_hash("snes", &zip_path),
            Some(md5_hex(&rom_bytes))
        );
        let _ = fs::remove_dir_all(&tmp);
    }
}
