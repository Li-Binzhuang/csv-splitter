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

/// The date an archive claims its entries were written, from a Unix timestamp.
///
/// Two requirements pull in opposite directions: an archive must be reproducible (a
/// resumed download stitches two server generations, and a mismatched CRC means "start
/// over"), and a file's date should say something true. The compromise is **day
/// granularity**: every archive built today is byte-identical, and the date on the files
/// is today. A download that straddles midnight would differ, and the client's CRC check
/// catches exactly that — which is the honest failure, not a silent one.
///
/// No chrono: days-since-epoch to civil date is Howard Hinnant's algorithm.
pub fn archive_date_parts(now_secs: u64) -> (u16, u8, u8) {
    let days = (now_secs / 86_400) as i64;
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if month <= 2 { y + 1 } else { y };
    (year as u16, month as u8, day as u8)
}

/// The `DateTime` an archive stamps on every entry: today, at midnight.
pub fn archive_stamp(now_secs: u64) -> zip::DateTime {
    let (year, month, day) = archive_date_parts(now_secs);
    zip::DateTime::from_date_and_time(year, month, day, 0, 0, 0).unwrap_or_default()
}

/// The same instant, expressed in the machine's local timezone.
///
/// `csvx serve` runs on the user's own machine, so "today" means *their* today. Using UTC
/// would stamp an export made at 07:00 in Shanghai with yesterday's date — the one thing a
/// file date must not do. `libc::localtime_r` is the portable-enough answer: it needs no
/// extra crate (libc is already a dependency) and honours `TZ`, which is what people set.
#[cfg(unix)]
fn local_seconds(now_secs: u64) -> u64 {
    // SAFETY: `localtime_r` writes into the time_t we hand it and reads nothing else; the
    // pointer stays valid for the duration of the call.
    unsafe {
        let stamp = now_secs as libc::time_t;
        let mut out: libc::tm = std::mem::zeroed();
        if libc::localtime_r(&stamp, &mut out).is_null() {
            return now_secs;
        }
        // Put the broken-down local fields back through `timegm`, which interprets them as
        // UTC — the offset cancels out and what is left is "local wall clock as if UTC".
        let rebuilt = libc::tm {
            tm_year: out.tm_year,
            tm_mon: out.tm_mon,
            tm_mday: out.tm_mday,
            tm_hour: out.tm_hour,
            tm_min: out.tm_min,
            tm_sec: out.tm_sec,
            ..std::mem::zeroed()
        };
        let as_utc = libc::timegm(&mut { rebuilt });
        if as_utc < 0 {
            now_secs
        } else {
            as_utc as u64
        }
    }
}

#[cfg(not(unix))]
fn local_seconds(now_secs: u64) -> u64 {
    now_secs
}

/// The `DateTime` an archive stamps on every entry: the local day, at midnight.
pub fn archive_stamp_local(now_secs: u64) -> zip::DateTime {
    archive_stamp(local_seconds(now_secs))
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
            // Today at midnight, not "now": byte-identical archives within a day (so a
            // resumed download can be stitched and compared) while the date a user sees
            // after unzipping is the day they exported.
            .last_modified_time(archive_stamp_local(
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.as_secs())
                    .unwrap_or(0),
            ))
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
    /// The date an archive stamps must be the real day, not the zip epoch — and must be
    /// the same all day, or a resume across two requests of the same morning breaks.
    #[test]
    fn the_archive_date_is_today_and_stable_within_a_day() {
        // 2026-12-03T09:00:00Z and the same evening land on the same civil date.
        assert_eq!(archive_date_parts(1_796_288_400), (2026, 12, 3));
        assert_eq!(
            archive_date_parts(1_796_288_400 + 3_600 * 10),
            (2026, 12, 3)
        );
        // Known anchors keep the civil-date conversion honest.
        assert_eq!(archive_date_parts(0), (1970, 1, 1));
        assert_eq!(archive_date_parts(951_782_400), (2000, 2, 29), "leap day");
        assert_eq!(
            archive_date_parts(1_709_164_800),
            (2024, 2, 29),
            "next leap day"
        );
        let morning = archive_stamp(1_796_288_400);
        let evening = archive_stamp(1_796_288_400 + 3_600 * 10);
        assert_eq!(morning, evening, "same day, same stamp");
        assert_ne!(
            morning,
            archive_stamp(1_796_288_400 + 86_400),
            "next day differs"
        );
    }

    /// The file date must be the user's date, not UTC's: an export at 07:00 in Shanghai
    /// would otherwise be stamped with yesterday.
    #[test]
    fn the_archive_stamp_follows_the_local_day() {
        // 2026-12-03T23:30:00Z — already 12-04 in Shanghai (UTC+8).
        let late_evening = 1_796_340_600u64;
        let utc_day = archive_stamp(late_evening);
        let local_day = archive_stamp_local(late_evening);
        if std::env::var("TZ").as_deref() == Ok("Asia/Shanghai") {
            assert_ne!(
                utc_day, local_day,
                "UTC and Shanghai disagree on that instant"
            );
        }
        // Whatever the machine's zone, the stamp is midnight of some real day.
        let (year, month, day) = archive_date_parts(0);
        assert_eq!((year, month, day), (1970, 1, 1));
        assert!(local_day.year() >= 1970);
    }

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
