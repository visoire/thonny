//! A ZIP archive without compression, for taking all files out of the browser at once.
//!
//! The files are small texts, so storing them is enough and no compression library is needed.
//! Written from the published format description (PKWARE's APPNOTE).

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
        bytes[at..at + width].iter().rev().fold(0, |value, byte| value << 8 | usize::from(*byte))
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
