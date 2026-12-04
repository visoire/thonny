//! ZIP archives: writing one without compression, for taking all files out of the browser at once,
//! and reading one, stored or deflated, for bringing files in.
//!
//! The files written are small, so storing them is enough. Written from the published format
//! description (PKWARE's APPNOTE).

use crate::workspace::{MAX_BINARY_BYTES, MAX_BINARY_TOTAL, MAX_FILES};

/// UTF-8 names.
const FLAGS: u16 = 1 << 11;
/// The browser's clock is not asked, so every file is dated 1 January 1980, the format's first day.
const DATE: u16 = 0x0021;
const VERSION: u16 = 20;

/// The archive holding `files`, each a name and its content. At most 65,535 files of 4 GB each,
/// far beyond what the editor opens.
pub fn archive<'a>(files: impl IntoIterator<Item = (&'a str, &'a [u8])>) -> Vec<u8> {
    let mut out = Vec::new();
    let mut directory = Vec::new();
    let mut count = 0u16;
    for (name, data) in files {
        let offset = length(out.len());
        let checksum = crc32(data);
        let size = length(data.len());
        let name_length = u16::try_from(name.len()).unwrap_or(u16::MAX);

        // What the entry before the data and the one in the directory have in common.
        let mut common = Vec::new();
        for value in [VERSION, FLAGS, 0, 0, DATE] {
            common.extend(value.to_le_bytes());
        }
        for value in [checksum, size, size] {
            common.extend(value.to_le_bytes());
        }
        common.extend(name_length.to_le_bytes());
        common.extend(0u16.to_le_bytes()); // no extra field

        out.extend(0x0403_4b50u32.to_le_bytes());
        out.extend(&common);
        out.extend(name.as_bytes());
        out.extend(data);

        directory.extend(0x0201_4b50u32.to_le_bytes());
        directory.extend(VERSION.to_le_bytes());
        directory.extend(&common);
        // No comment, first disk, no attributes.
        directory.extend([0; 10]);
        directory.extend(offset.to_le_bytes());
        directory.extend(name.as_bytes());
        count = count.saturating_add(1);
    }

    let start = length(out.len());
    let size = length(directory.len());
    out.extend(directory);
    out.extend(0x0605_4b50u32.to_le_bytes());
    out.extend([0; 4]); // this disk, and the disk with the directory
    out.extend(count.to_le_bytes());
    out.extend(count.to_le_bytes());
    out.extend(size.to_le_bytes());
    out.extend(start.to_le_bytes());
    out.extend(0u16.to_le_bytes()); // no comment
    out
}

/// Why an archive cannot be read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ZipError {
    /// Not a ZIP archive, cut off or damaged.
    Damaged,
    /// Protected with a password, ZIP64 or a compression other than deflate.
    Unsupported,
}

/// What an archive holds. A content is `None` where the file is too large to be taken.
pub type Entries = Vec<(String, Option<Vec<u8>>)>;

fn number(bytes: &[u8], at: usize, width: usize) -> Option<usize> {
    let part = bytes.get(at..at.checked_add(width)?)?;
    Some(part.iter().rev().fold(0, |value, byte| value << 8 | usize::from(*byte)))
}

/// Folders, and what file managers add by themselves.
fn left_out(name: &str) -> bool {
    name.ends_with('/')
        || name
            .split('/')
            .any(|part| part == "__MACOSX" || part == "__pycache__" || part.starts_with('.') && part != "..")
}

/// The files of `archive`, in its order, with `/` between folders. Names are given as they are: the
/// caller decides which it can keep. No file larger than [`MAX_BINARY_BYTES`] is unpacked and no
/// more than [`MAX_BINARY_TOTAL`] altogether; what an archive claims to hold is never trusted
/// beyond that. Entries past twice the number of files that can be open are not looked at.
pub fn entries(archive: &[u8]) -> Result<Entries, ZipError> {
    use ZipError::{Damaged, Unsupported};
    // The record at the end, which a comment may follow.
    let last = archive.len().checked_sub(22).ok_or(Damaged)?;
    let end = (last.saturating_sub(usize::from(u16::MAX))..=last)
        .rev()
        .find(|at| number(archive, *at, 4) == Some(0x0605_4b50) && number(archive, at + 20, 2) == Some(last - at))
        .ok_or(Damaged)?;
    let count = number(archive, end + 10, 2).ok_or(Damaged)?;
    let mut at = number(archive, end + 16, 4).ok_or(Damaged)?;
    if count == usize::from(u16::MAX) || u32::try_from(at) == Ok(u32::MAX) {
        return Err(Unsupported);
    }
    let mut found = Entries::new();
    let mut total = 0;
    for _ in 0..count {
        let field = |offset: usize, width: usize| number(archive, at + offset, width).ok_or(Damaged);
        if field(0, 4)? != 0x0201_4b50 {
            return Err(Damaged);
        }
        let (flags, method, checksum) = (field(8, 2)?, field(10, 2)?, field(16, 4)?);
        let (packed, size) = (field(20, 4)?, field(24, 4)?);
        let (name_length, extra, comment) = (field(28, 2)?, field(30, 2)?, field(32, 2)?);
        let local = field(42, 4)?;
        let name = archive.get(at + 46..at + 46 + name_length).ok_or(Damaged)?;
        // Some Windows tools write backslashes.
        let name = String::from_utf8_lossy(name).replace('\\', "/");
        at += 46 + name_length + extra + comment;
        if left_out(&name) {
            continue;
        }
        if found.len() == 2 * MAX_FILES {
            break;
        }
        if flags & 1 != 0 || !matches!(method, 0 | 8) {
            return Err(Unsupported);
        }
        if size > MAX_BINARY_BYTES || total + size > MAX_BINARY_TOTAL {
            found.push((name, None));
            continue;
        }
        if number(archive, local, 4) != Some(0x0403_4b50) {
            return Err(Damaged);
        }
        let skip = |offset: usize| number(archive, local + offset, 2).ok_or(Damaged);
        let start = local + 30 + skip(26)? + skip(28)?;
        let data = archive.get(start..start.checked_add(packed).ok_or(Damaged)?).ok_or(Damaged)?;
        let content = match method {
            0 => data.to_vec(),
            _ => miniz_oxide::inflate::decompress_to_vec_with_limit(data, size).map_err(|_| Damaged)?,
        };
        if content.len() != size || usize::try_from(crc32(&content)) != Ok(checksum) {
            return Err(Damaged);
        }
        total += size;
        found.push((name, Some(content)));
    }
    Ok(found)
}

fn length(bytes: usize) -> u32 {
    u32::try_from(bytes).unwrap_or(u32::MAX)
}

/// CRC-32 as ZIP uses it (polynomial 0xEDB88320, reflected).
fn crc32(data: &[u8]) -> u32 {
    !data.iter().fold(u32::MAX, |crc, byte| {
        (0..8).fold(crc ^ u32::from(*byte), |crc, _| (crc >> 1) ^ (0xEDB8_8320 & (crc & 1).wrapping_neg()))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn number(bytes: &[u8], at: usize, width: usize) -> usize {
        super::number(bytes, at, width).unwrap()
    }

    /// `main.py` and `daten/werte.csv`, deflated, with a folder and a Mac file beside them, as made
    /// by Python's `zipfile`.
    const DEFLATED: &str = "504b030414000000080000002100a4bd6438170000002c010000070000006d61696e2e70792b28cacc2bd150f748ccc9c957d7e42a18e596e0e40200504b03041400000000000000210000000000000000000000000006000000646174656e2f504b030414000000080000002100f5219cd10d0000002c0100000f000000646174656e2f77657274652e63737633b436b236e6321c25ad099300504b0304140000000800000021008316dc8c0300000001000000120000005f5f4d41434f53582f2e5f6d61696e2e7079ab0000504b0102140014000000080000002100a4bd6438170000002c0100000700000000000000000000008001000000006d61696e2e7079504b010214001400000000000000210000000000000000000000000006000000000000000000000080013c000000646174656e2f504b0102140014000000080000002100f5219cd10d0000002c0100000f0000000000000000000000800160000000646174656e2f77657274652e637376504b01021400140000000800000021008316dc8c030000000100000012000000000000000000000080019a0000005f5f4d41434f53582f2e5f6d61696e2e7079504b05060000000004000400e6000000cd0000000000";

    #[test]
    fn archives_are_read_stored_or_deflated() {
        let files: [(&str, &[u8]); 2] = [("main.py", b"print(1)\n"), ("daten/Größe.bin", &[0, 0xff])];
        let read = entries(&archive(files)).unwrap();
        assert_eq!(read, files.map(|(name, data)| (name.to_owned(), Some(data.to_vec()))));

        let deflated: Vec<u8> =
            (0..DEFLATED.len() / 2).map(|at| u8::from_str_radix(&DEFLATED[2 * at..2 * at + 2], 16).unwrap()).collect();
        let read = entries(&deflated).unwrap();
        let names: Vec<_> = read.iter().map(|(name, _)| name.as_str()).collect();
        assert_eq!(names, ["main.py", "daten/werte.csv"]);
        assert_eq!(read[0].1.as_deref(), Some("print('Hallo')\n".repeat(20).as_bytes()));
        assert_eq!(read[1].1.as_deref(), Some("1;2;3\n".repeat(50).as_bytes()));
    }

    #[test]
    fn damaged_and_oversized_archives_do_no_harm() {
        let good = archive([("a.txt", b"abc".as_slice())]);
        for cut in 0..good.len() {
            assert!(entries(&good[..cut]).is_err(), "cut at {cut}");
        }
        // Every byte wrong once: an error or other content, never a panic.
        for at in 0..good.len() {
            let mut bad = good.clone();
            bad[at] ^= 0xff;
            let _ = entries(&bad);
        }
        let large = vec![0_u8; MAX_BINARY_BYTES + 1];
        let read = entries(&archive([("gross.bin", large.as_slice()), ("klein.txt", b"1".as_slice())])).unwrap();
        assert_eq!(read, [("gross.bin".to_owned(), None), ("klein.txt".to_owned(), Some(b"1".to_vec()))]);
    }

    #[test]
    fn the_checksum_is_the_standard_one() {
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
        assert_eq!(crc32(b""), 0);
    }

    #[test]
    fn every_file_can_be_found_from_the_end_of_the_archive() {
        let files: [(&str, &[u8]); 3] = [("main.py", b"print(1)\n"), ("leer.txt", b""), ("Größe.py", "ß".as_bytes())];
        let zip = archive(files);

        let end = zip.len() - 22;
        assert_eq!(number(&zip, end, 4), 0x0605_4b50);
        assert_eq!(number(&zip, end + 10, 2), files.len());
        let mut at = number(&zip, end + 16, 4);
        assert_eq!(at + number(&zip, end + 12, 4), end);

        for (name, data) in files {
            assert_eq!(number(&zip, at, 4), 0x0201_4b50);
            assert_eq!(number(&zip, at + 8, 2), usize::from(FLAGS));
            assert_eq!(number(&zip, at + 16, 4), crc32(data) as usize);
            assert_eq!(number(&zip, at + 24, 4), data.len());
            let length = number(&zip, at + 28, 2);
            assert_eq!(&zip[at + 46..at + 46 + length], name.as_bytes());

            let local = number(&zip, at + 42, 4);
            assert_eq!(number(&zip, local, 4), 0x0403_4b50);
            let content = local + 30 + number(&zip, local + 26, 2) + number(&zip, local + 28, 2);
            assert_eq!(&zip[content..content + data.len()], data);
            at += 46 + length;
        }
        assert_eq!(at, end);
    }
}
