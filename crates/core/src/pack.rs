use crate::types::{ProgressEvent, ProgressSender};
use std::fs::{self, File};
use std::io::{self, BufReader, BufWriter};
use std::path::{Path, PathBuf};

/// Pack chunk files into a container. Tar keeps the file names; zip also
/// compresses, so callers usually pass raw `.csv` chunks for zip and compressed
/// chunks for tar.
pub fn pack(
    files: &[PathBuf],
    output: &Path,
    zip: bool,
    buf_size: usize,
    tx: &ProgressSender,
) -> io::Result<()> {
    if zip {
        pack_zip(files, output, buf_size)
    } else {
        pack_tar(files, output, buf_size, tx)
    }
}

pub fn pack_tar(
    files: &[PathBuf],
    output: &Path,
    buf_size: usize,
    tx: &ProgressSender,
) -> io::Result<()> {
    let io_buf = buf_size.clamp(256 * 1024, 8 * 1024 * 1024);
    let tar_file = BufWriter::with_capacity(io_buf, File::create(output)?);
    let mut archive = tar::Builder::new(tar_file);
    let mut bytes_done: u64 = 0;

    for path in files {
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| "chunk.csv".to_string());
        let fsize = fs::metadata(path)?.len();

        let mut header = tar::Header::new_gnu();
        header.set_size(fsize);
        header.set_mode(0o644);
        header.set_cksum();

        let r = BufReader::with_capacity(io_buf, File::open(path)?);
        archive.append_data(&mut header, &name, r)?;

        bytes_done += fsize;
        tx.send(ProgressEvent::Progress { bytes: bytes_done }).ok();
    }

    archive.finish()?;
    Ok(())
}

/// Pack the already-written CSV chunks into a single real zip archive.
pub fn pack_zip(files: &[PathBuf], output: &Path, buf_size: usize) -> io::Result<()> {
    use zip::write::SimpleFileOptions;
    use zip::{CompressionMethod, ZipWriter};

    let io_buf = buf_size.clamp(256 * 1024, 8 * 1024 * 1024);
    let file = File::create(output)?;
    let mut zip = ZipWriter::new(BufWriter::with_capacity(io_buf, file));
    let options = SimpleFileOptions::default()
        .compression_method(CompressionMethod::Deflated)
        .large_file(true);

    for path in files {
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| "chunk.csv".to_string());
        zip.start_file(name, options)
            .map_err(|e| io::Error::other(e.to_string()))?;
        let mut f = BufReader::with_capacity(io_buf, File::open(path)?);
        io::copy(&mut f, &mut zip)?;
    }
    zip.finish().map_err(|e| io::Error::other(e.to_string()))?;
    Ok(())
}

/// A zip archive grown one volume at a time, as the volumes are read.
///
/// `pack_zip` wants every chunk on disk first. An export produces its volumes
/// from a single pass over the sheet, so it cannot hand `pack_zip` a directory
/// without writing a second copy of the data; this writer appends one entry per
/// volume and never holds more than one volume in memory.
pub struct ZipVolumeWriter {
    zip: zip::ZipWriter<BufWriter<File>>,
    options: zip::write::SimpleFileOptions,
}

impl ZipVolumeWriter {
    pub fn create(output: &Path, buf_size: usize) -> io::Result<Self> {
        use zip::CompressionMethod;
        let io_buf = buf_size.clamp(256 * 1024, 8 * 1024 * 1024);
        let file = File::create(output)?;
        let options = zip::write::SimpleFileOptions::default()
            // A fixed DOS timestamp (1980-01-01, the zip epoch) instead of "now": the same
            // rows then pack to the same bytes every time, so a resumed download can be
            // stitched and compared, and two people exporting the same sheet get the same
            // archive. The current time was making every generation differ by a few bytes.
            .last_modified_time(zip::DateTime::default())
            .compression_method(CompressionMethod::Deflated)
            // Level 1: a 264 MB CSV exports in a few seconds instead of twenty,
            // and still lands near a quarter of its size.
            .compression_level(Some(1))
            .large_file(true);
        Ok(Self {
            zip: zip::ZipWriter::new(BufWriter::with_capacity(io_buf, file)),
            options,
        })
    }

    /// Add one volume under `name`. Entries appear in the order they are added.
    pub fn put(&mut self, name: &str, bytes: &[u8]) -> io::Result<()> {
        self.zip
            .start_file(name, self.options)
            .map_err(|e| io::Error::other(e.to_string()))?;
        use std::io::Write;
        self.zip.write_all(bytes)
    }

    pub fn finish(self) -> io::Result<()> {
        self.zip
            .finish()
            .map_err(|e| io::Error::other(e.to_string()))?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read;

    /// Two volumes must come back as one archive: names in order, and the bytes
    /// of each entry exactly what the caller handed over (a wrong CRC, a shifted
    /// header or a dropped row all show up here).
    #[test]
    fn two_volumes_become_one_zip_with_matching_entries() {
        let dir = crate::tempdir::TempDir::new("zipvol").unwrap();
        let out = dir.path().join("orders-parts.zip");
        let first: &[u8] = b"id,city,amount\n1,CDMX,10.50\n2,Berlin,7.00\n";
        let second: &[u8] = b"id,city,amount\n3,Rome,12.25\n";

        let mut writer = ZipVolumeWriter::create(&out, 1 << 20).unwrap();
        writer.put("orders-part1.csv", first).unwrap();
        writer.put("orders-part2.csv", second).unwrap();
        writer.finish().unwrap();

        let file = File::open(&out).unwrap();
        let mut archive = zip::ZipArchive::new(file).unwrap();
        assert_eq!(archive.len(), 2, "one zip, one entry per volume");
        let names: Vec<String> = (0..archive.len())
            .map(|i| archive.by_index(i).unwrap().name().to_string())
            .collect();
        assert_eq!(names, vec!["orders-part1.csv", "orders-part2.csv"]);

        let mut total_uncompressed = 0u64;
        for (index, expected) in [first, second].iter().enumerate() {
            let mut entry = archive.by_index(index).unwrap();
            let mut bytes = Vec::new();
            entry.read_to_end(&mut bytes).unwrap();
            assert_eq!(entry.size(), expected.len() as u64, "entry byte count");
            assert_eq!(&bytes, expected, "entry content");
            total_uncompressed += entry.size();
        }
        assert_eq!(
            total_uncompressed,
            (first.len() + second.len()) as u64,
            "the archive holds every byte of both volumes"
        );
        let archive_bytes = fs::metadata(&out).unwrap().len();
        // Timestamps pinned: the same rows must produce the same archive twice, or a
        // resumed download stitches two generations that can never match.
        let again = dir.path().join("orders-parts-again.zip");
        let mut writer = ZipVolumeWriter::create(&again, 1 << 20).unwrap();
        writer.put("orders-part1.csv", first).unwrap();
        writer.put("orders-part2.csv", second).unwrap();
        writer.finish().unwrap();
        assert_eq!(
            fs::read(&out).unwrap(),
            fs::read(&again).unwrap(),
            "packing the same rows twice must give the same bytes"
        );
        assert!(
            archive_bytes > 0 && archive_bytes < total_uncompressed + 4096,
            "archive size {archive_bytes} should be the two volumes plus small headers"
        );
    }
}
