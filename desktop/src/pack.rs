//! Whose data an RSDK pack has. The `Data.rsdk` of every game has the same name, and its inside is what tells them apart.

use md5::{Digest, Md5};
use std::{
    fs::File,
    io::{self, Read, Seek, SeekFrom},
    path::Path,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Pack {
    Sonic1,
    Sonic2,
    SonicCd,
    Mania,
    /// Not a pack, but the cartridge of Sonic & Knuckles with that of Sonic 3 on it.
    Sonic3K,
    /// It is of Sonic 1 or 2, and it does not say which.
    #[serde(skip)]
    Either,
}

/// More files than any of them has, so as not to read without end what is not a pack.
const MOST_FILES: u16 = 0x1400;
const CONFIG: &str = "data/game/gameconfig.bin";

/// Whether it is the only cartridge that Sonic 3 A.I.R. takes: it checks it so, after putting right a byte that is not the same in all the copies.
pub fn is_sonic_3k(data: &[u8]) -> bool {
    const SIZE: usize = 0x40_0000;
    const PUT_RIGHT: usize = 0x20_01f0;
    data.len() == SIZE && {
        let blocks = data.as_chunks().0.iter().enumerate().map(|(i, block)| {
            let mut block: [u8; 8] = *block;
            if i == PUT_RIGHT / 8 {
                block[0] = 0x4a;
            }
            u64::from_le_bytes(block)
        });
        murmur(SIZE, blocks) == 0x3449_83ff_cfef_f8cb
    }
}

const PRIME: u64 = 0xc6a4_a793_5bd1_e995;

/// MurmurHash64A, without a seed, of a size that is a multiple of eight.
fn murmur(size: usize, blocks: impl Iterator<Item = u64>) -> u64 {
    let mix = |block: u64| (block ^ block >> 47).wrapping_mul(PRIME);
    let all = blocks.fold((size as u64).wrapping_mul(PRIME), |all, block| {
        (all ^ mix(block.wrapping_mul(PRIME))).wrapping_mul(PRIME)
    });
    let all = mix(all);
    all ^ all >> 47
}

/// `None` if it is not a pack of these games.
pub fn of(path: &Path) -> io::Result<Option<Pack>> {
    let mut file = File::open(path)?;
    let mut start = [0; 8];
    if file.read_exact(&mut start).is_err() {
        return Ok(None);
    }
    Ok(match &start[..6] {
        b"RSDKv5" => Some(Pack::Mania),
        b"RSDKvB" => Some(title(&mut file, u16::from_le_bytes([start[6], start[7]]))?.map_or(Pack::Either, |title| {
            // As the engine itself does it.
            if title.contains("Sonic 1") { Pack::Sonic1 } else { Pack::Sonic2 }
        })),
        _ => is_third(&mut file)?.then_some(Pack::SonicCd),
    })
}

/// The third version has no mark of its own: the size of the header, how many folders, and their names, of which the first ones are in
/// `Data/`.
fn is_third(file: &mut File) -> io::Result<bool> {
    file.seek(SeekFrom::Start(0))?;
    let mut start = Vec::new();
    file.take(6 + 1 + 255).read_to_end(&mut start)?;
    let Some((&length, name)) = start.get(6).zip(start.get(7..)) else { return Ok(false) };
    let name = name.get(..length.into()).unwrap_or_default();
    Ok(name.iter().map(|byte| byte ^ (0xff - length)).take(5).eq(*b"Data/"))
}

/// The name of the game, that its configuration starts with. Its first 16 letters, as they are all that is needed, and the rest is hidden in a
/// longer way.
fn title(file: &mut File, files: u16) -> io::Result<Option<String>> {
    let wanted = digest(CONFIG);
    let mut entry = [0; 24];
    for _ in 0..files.min(MOST_FILES) {
        if file.read_exact(&mut entry).is_err() {
            return Ok(None);
        }
        if entry[..16] != wanted {
            continue;
        }
        let number = |at: usize| u32::from_le_bytes(entry[at..at + 4].try_into().expect("four bytes"));
        let (offset, size) = (number(16), number(20));
        let mut start = [0; 16];
        file.seek(SeekFrom::Start(offset.into()))?;
        if file.read_exact(&mut start).is_err() {
            return Ok(None);
        }
        if size & 0x8000_0000 != 0 {
            hide(&mut start, size & 0x7fff_ffff);
        }
        let name = &start[1..][..usize::from(start[0]).min(15)];
        let is_text = !name.is_empty() && name.iter().all(|byte| (b' '..=b'~').contains(byte));
        return Ok(is_text.then(|| String::from_utf8_lossy(name).into_owned()));
    }
    Ok(None)
}

/// The MD5 of a text, with the bytes of each of its four numbers the other way round.
fn digest(text: &str) -> [u8; 16] {
    let mut digest: [u8; 16] = Md5::digest(text).into();
    digest.chunks_exact_mut(4).for_each(<[u8]>::reverse);
    digest
}

/// Shows the first bytes of a file of that size.
fn hide(data: &mut [u8; 16], size: u32) {
    let (one, other) = (digest(&size.to_string()), digest(&((size >> 1) + 1).to_string()));
    let number = ((size & 0x1fc) >> 2) as u8;
    let (mut at, mut swapped) = (8, false);
    for (byte, key) in data.iter_mut().zip(one) {
        *byte ^= other[at] ^ number;
        if swapped {
            *byte = byte.rotate_left(4);
        }
        *byte ^= key;
        at += 1;
        if at > 12 {
            (at, swapped) = (0, !swapped);
        }
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::files::tests::Temporary;
    use std::fs;

    /// A pack that only has the configuration of a game.
    pub fn fourth(title: &str, hidden: bool) -> Vec<u8> {
        let mut config = vec![title.len() as u8];
        config.extend(title.as_bytes());
        config.resize(600, 0);
        let mut size = config.len() as u32;
        if hidden {
            // The other way round: first the last thing.
            let (one, other) = (digest(&size.to_string()), digest(&((size >> 1) + 1).to_string()));
            let number = ((size & 0x1fc) >> 2) as u8;
            for i in 0..16 {
                let swapped = (5..18).contains(&i);
                let mut byte = config[i] ^ one[i];
                if swapped {
                    byte = byte.rotate_left(4);
                }
                config[i] = byte ^ other[(i + 8) % 13] ^ number;
            }
            size |= 0x8000_0000;
        }
        let mut pack = b"RSDKvB\x02\0".to_vec();
        pack.extend([7; 24]);
        pack.extend(digest(CONFIG));
        pack.extend((8 + 2 * 24_u32).to_le_bytes());
        pack.extend(size.to_le_bytes());
        pack.extend(config);
        pack
    }

    pub fn third() -> Vec<u8> {
        let name = b"Data/Animations/";
        let mut pack = vec![0, 1, 0, 0, 1, 0, name.len() as u8];
        pack.extend(name.map(|byte| byte ^ (0xff - name.len() as u8)));
        pack
    }

    /// Not the cartridge, but something that its checksum does not tell from it: the last block is made for that.
    pub fn sonic_3k() -> Vec<u8> {
        let inverse = (0..6).fold(1_u64, |x, _| x.wrapping_mul(2_u64.wrapping_sub(PRIME.wrapping_mul(x))));
        // `x ^ x >> 47` undoes itself.
        let back = |x: u64| x ^ x >> 47;
        let size = 0x40_0000_usize;
        let mut data = vec![0; size];
        data[0x20_01f0] = 0x4a;
        let before =
            data.as_chunks::<8>().0[..size / 8 - 1].iter().fold((size as u64).wrapping_mul(PRIME), |all, block| {
                let block = u64::from_le_bytes(*block).wrapping_mul(PRIME);
                (all ^ back(block).wrapping_mul(PRIME)).wrapping_mul(PRIME)
            });
        let all = back(back(0x3449_83ff_cfef_f8cb).wrapping_mul(inverse));
        let block = back((all.wrapping_mul(inverse) ^ before).wrapping_mul(inverse)).wrapping_mul(inverse);
        data[size - 8..].copy_from_slice(&block.to_le_bytes());
        data
    }

    #[test]
    fn the_cartridge_of_sonic_3_air_is_known_by_its_checksum() {
        let mut data = sonic_3k();
        assert!(is_sonic_3k(&data));
        data[0x20_01f0] = 0x45;
        assert!(is_sonic_3k(&data));
        data[0x20_01f1] = 1;
        assert!(!is_sonic_3k(&data));
        assert!(!is_sonic_3k(&data[8..]));
        // The reference implementation's.
        assert_eq!(murmur(8, [u64::from_le_bytes(*b"12345678")].into_iter()), 0x758f_67d1_62b2_d202);
    }

    #[test]
    fn a_pack_says_whose_it_is() {
        let folder = Temporary::new();
        let of = |data: &[u8]| {
            let path = folder.0.join("Data.rsdk");
            fs::write(&path, data).unwrap();
            of(&path).unwrap()
        };
        for hidden in [false, true] {
            assert_eq!(of(&fourth("Sonic 1", hidden)), Some(Pack::Sonic1));
            assert_eq!(of(&fourth("Sonic 2", hidden)), Some(Pack::Sonic2));
        }
        assert_eq!(of(&third()), Some(Pack::SonicCd));
        assert_eq!(of(b"RSDKv5\x01\0 and more"), Some(Pack::Mania));
        // Without the configuration, or cut.
        assert_eq!(of(b"RSDKvB\x09\0 and more"), Some(Pack::Either));
        assert_eq!(of(&fourth("\x01\x02", false)), Some(Pack::Either));
        for other in [&b""[..], b"RSDK", b"something else, that is not a pack at all"] {
            assert_eq!(of(other), None);
        }
    }

    /// The engine reads the four numbers of an MD5 with their bytes the other way round.
    #[test]
    fn the_names_of_the_files_are_those_of_the_engine() {
        let hex = |bytes: [u8; 16]| bytes.iter().map(|byte| format!("{byte:02x}")).collect::<String>();
        // `printf abc | md5sum`: 900150983cd24fb0d6963f7d28e17f72
        assert_eq!(hex(digest("abc")), "98500190b04fd23c7d3f96d6727fe128");
    }
}
