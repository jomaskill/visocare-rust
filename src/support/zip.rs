//! Just enough of the ZIP format to send files one after another without
//! holding the archive in memory. Entries are stored, not compressed: PDFs
//! and JPEGs already are.

use laravel::time::civil;

const VERSION: u16 = 20;
/// Bit 11: names are UTF-8.
const FLAGS: u16 = 1 << 11;

/// An archive past what the format holds without its 64-bit extension.
#[derive(Debug, thiserror::Error)]
#[error("The archive is larger than a ZIP file without ZIP64 can be.")]
pub struct ArchiveTooLarge;

/// Tracks what was sent, for the directory that closes the archive.
pub struct Archive {
    modified: civil::DateTime,
    directory: Vec<u8>,
    entries: u16,
    offset: u32,
}

impl Archive {
    /// Every entry is dated `modified`.
    pub fn new(modified: civil::DateTime) -> Self {
        Self {
            modified,
            directory: Vec::new(),
            entries: 0,
            offset: 0,
        }
    }

    /// The header to send right before `contents`.
    pub fn header(&mut self, name: &str, contents: &[u8]) -> Result<Vec<u8>, ArchiveTooLarge> {
        let size = u32::try_from(contents.len()).map_err(|_| ArchiveTooLarge)?;
        let name_length = u16::try_from(name.len()).map_err(|_| ArchiveTooLarge)?;
        let (time, date) = self.dos_time();

        let mut shared = Vec::new();
        for field in [VERSION, FLAGS, 0, time, date] {
            shared.extend(field.to_le_bytes());
        }
        for field in [crc32fast::hash(contents), size, size] {
            shared.extend(field.to_le_bytes());
        }
        shared.extend(name_length.to_le_bytes());
        shared.extend(0u16.to_le_bytes());

        let mut header = b"PK\x03\x04".to_vec();
        header.extend(&shared);
        header.extend(name.as_bytes());

        self.directory.extend(b"PK\x01\x02");
        self.directory.extend(VERSION.to_le_bytes());
        self.directory.extend(&shared);
        // Comment length, disk number, internal and external attributes.
        self.directory.extend([0; 10]);
        self.directory.extend(self.offset.to_le_bytes());
        self.directory.extend(name.as_bytes());

        let written = u32::try_from(header.len()).map_err(|_| ArchiveTooLarge)?;
        self.offset = self
            .offset
            .checked_add(written)
            .and_then(|offset| offset.checked_add(size))
            .ok_or(ArchiveTooLarge)?;
        self.entries = self.entries.checked_add(1).ok_or(ArchiveTooLarge)?;

        Ok(header)
    }

    /// The directory that ends the archive.
    pub fn finish(self) -> Result<Vec<u8>, ArchiveTooLarge> {
        let size = u32::try_from(self.directory.len()).map_err(|_| ArchiveTooLarge)?;
        let mut end = self.directory;

        end.extend(b"PK\x05\x06");
        end.extend([0; 4]);
        end.extend(self.entries.to_le_bytes());
        end.extend(self.entries.to_le_bytes());
        end.extend(size.to_le_bytes());
        end.extend(self.offset.to_le_bytes());
        end.extend([0; 2]);

        Ok(end)
    }

    fn dos_time(&self) -> (u16, u16) {
        let at = self.modified;
        let part = |value: i8| u16::try_from(value).unwrap_or_default();
        let year = u16::try_from(at.year() - 1980).unwrap_or_default();

        (
            part(at.hour()) << 11 | part(at.minute()) << 5 | (part(at.second()) / 2),
            year << 9 | part(at.month()) << 5 | part(at.day()),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_directory_points_at_every_entry() -> Result<(), ArchiveTooLarge> {
        let mut archive = Archive::new(civil::date(2026, 9, 10).at(14, 30, 10, 0));
        let mut bytes = archive.header("a.txt", b"123456789")?;
        bytes.extend(b"123456789");
        let second = u32::try_from(bytes.len()).map_err(|_| ArchiveTooLarge)?;
        bytes.extend(archive.header("fotos/b.txt", b"b")?);
        bytes.extend(b"b");
        let directory = bytes.len();
        bytes.extend(archive.finish()?);

        // The published CRC-32 check value for "123456789".
        assert_eq!(bytes[14..18], 0xCBF4_3926u32.to_le_bytes());
        let entry = &bytes[directory + 46 + "a.txt".len()..];
        assert_eq!(entry[..4], *b"PK\x01\x02");
        assert_eq!(entry[42..46], second.to_le_bytes());
        assert_eq!(entry[46..57], *b"fotos/b.txt");

        Ok(())
    }
}
