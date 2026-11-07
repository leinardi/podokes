// Copyright 2026 Roberto Leinardi.
//
// This program is free software: you can redistribute it and/or modify
// it under the terms of the GNU General Public License as published by
// the Free Software Foundation, either version 3 of the License, or
// (at your option) any later version.
//
// This program is distributed in the hope that it will be useful,
// but WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
// GNU General Public License for more details.
//
// You should have received a copy of the GNU General Public License
// along with this program.  If not, see <https://www.gnu.org/licenses/>.

use std::{collections::BTreeMap, sync::mpsc, time::Duration};

use super::*;

const BLOCK: usize = 1 << 20;

/// What was written, by offset, with an answer for each request.
struct Fake<F> {
    blocks: Mutex<BTreeMap<u64, Vec<u8>>>,
    answer: F,
}

impl<F: Fn(u64, usize) -> io::Result<usize> + Sync> Fake<F> {
    fn new(answer: F) -> Self {
        Self {
            blocks: Mutex::default(),
            answer,
        }
    }

    /// The data in order, if it has no hole and no overlap.
    fn contents(self) -> Vec<u8> {
        let mut all = Vec::new();
        for (offset, bytes) in self.blocks.into_inner().unwrap() {
            assert_eq!(offset, all.len() as u64);
            all.extend(bytes);
        }
        all
    }
}

impl<F: Fn(u64, usize) -> io::Result<usize> + Sync> Sink for Fake<F> {
    fn write_at(&self, bytes: &[u8], offset: u64) -> io::Result<usize> {
        assert_eq!(bytes.as_ptr().align_offset(ALIGNMENT), 0);
        assert_eq!(bytes.len() % ALIGNMENT, 0);
        assert_eq!(offset % ALIGNMENT as u64, 0);
        let count = (self.answer)(offset, bytes.len())?;
        self.blocks
            .lock()
            .unwrap()
            .insert(offset, bytes[..count].to_vec());
        Ok(count)
    }
}

#[test]
fn threads_fill_the_file_once_with_data_that_does_not_repeat() {
    let fake = Fake::new(|_, length| Ok(length));
    let progress = Progress::new(9 * MIB);
    assert!(fill(&fake, &progress, 4, 2 * BLOCK).unwrap());
    assert_eq!(progress.written(), 9 * MIB);
    let contents = fake.contents();
    assert_eq!(contents.len() as u64, 9 * MIB);
    let mut pages: Vec<&[u8]> = contents.chunks(ALIGNMENT).collect();
    let count = pages.len();
    pages.sort_unstable();
    pages.dedup();
    assert_eq!(pages.len(), count, "no page is there twice");
    // Every value of a byte is about as frequent as the others.
    let mut frequency = [0_u32; 256];
    for byte in contents {
        frequency[usize::from(byte)] += 1;
    }
    let mean = u32::try_from(9 * MIB / 256).unwrap();
    assert!(
        frequency
            .iter()
            .all(|count| count.abs_diff(mean) < mean / 20)
    );
}

#[test]
fn a_short_write_goes_on_where_direct_io_can() {
    // The drive takes 5000 bytes of a longer request: 4096 of them count.
    let fake = Fake::new(|_, length| Ok(if length > 8192 { 5000 } else { length }));
    let progress = Progress::new(MIB);
    assert!(fill(&fake, &progress, 1, BLOCK).unwrap());
    let blocks = fake.blocks.into_inner().unwrap();
    let mut end = 0;
    for (offset, bytes) in blocks {
        assert!(offset <= end, "no hole before {offset}");
        end = offset + bytes.len() as u64;
    }
    assert_eq!(end, MIB);
    // What the drive wrote twice counts twice.
    assert!(progress.written() > MIB);
}

#[test]
fn a_full_filesystem_ends_every_thread() {
    let fake = Fake::new(|offset, length| {
        if offset >= 3 * MIB {
            Err(Errno::NOSPC.into())
        } else {
            Ok(length)
        }
    });
    let progress = Progress::new(1000 * MIB);
    let error = fill(&fake, &progress, 4, BLOCK).unwrap_err();
    assert_eq!(error.kind(), io::ErrorKind::StorageFull);
    assert_eq!(progress.written(), 3 * MIB);
}

#[test]
fn a_stop_in_a_request_lets_it_end_and_submits_no_other() {
    let (entered, entries) = mpsc::channel();
    let (release, released) = mpsc::channel::<()>();
    let released = Mutex::new(released);
    let fake = Fake::new(move |offset, length| {
        entered.send(offset).unwrap();
        released.lock().unwrap().recv().unwrap();
        Ok(length)
    });
    let progress = Progress::new(100 * MIB);
    thread::scope(|scope| {
        let writing = scope.spawn(|| fill(&fake, &progress, 1, BLOCK).unwrap());
        assert_eq!(entries.recv().unwrap(), 0);
        // The drive holds the request. The stop does not wait for it.
        progress.stop();
        assert_eq!(progress.written(), 0);
        assert!(!writing.is_finished());
        release.send(()).unwrap();
        assert!(!writing.join().unwrap(), "the file is not complete");
    });
    assert_eq!(progress.written(), MIB);
    assert_eq!(
        entries.recv_timeout(Duration::from_millis(1)),
        Err(mpsc::RecvTimeoutError::Timeout),
        "one request was submitted"
    );
}

#[test]
fn a_stop_between_the_parts_of_a_block_is_not_a_complete_file() {
    let progress = Progress::new(MIB);
    let fake = Fake::new(|_, _| {
        progress.stop();
        Ok(ALIGNMENT)
    });
    assert!(!fill(&fake, &progress, 1, BLOCK).unwrap());
    assert_eq!(progress.written(), 4096);
}

#[test]
fn a_stop_after_the_last_block_changes_nothing() {
    let progress = Progress::new(MIB);
    let fake = Fake::new(|_, length| {
        progress.stop();
        Ok(length)
    });
    assert!(fill(&fake, &progress, 1, BLOCK).unwrap());
}

#[test]
fn a_file_can_become_smaller_while_it_is_written() {
    let dir = tempfile::tempdir().unwrap();
    let file = File::create_new(dir.path().join("f")).unwrap();
    let progress = Progress::new(64 * MIB);
    progress.shrink_to(5 * MIB + 1);
    // Never larger again.
    progress.shrink_to(20 * MIB);
    let written = write(&file, &progress, Layout::default()).unwrap();
    assert!(written.is_complete);
    assert_eq!(written.bytes, 5 * MIB);
    assert_eq!(file.metadata().unwrap().len(), 5 * MIB);
}

/// Makes the file smaller than what is written already.
struct Shrinking<'a>(&'a File, &'a Progress);
impl Sink for Shrinking<'_> {
    fn write_at(&self, bytes: &[u8], offset: u64) -> io::Result<usize> {
        if offset >= 3 * MIB {
            self.1.shrink_to(2 * MIB);
        }
        Sink::write_at(self.0, bytes, offset)
    }
}

#[test]
fn a_file_that_shrinks_below_what_is_written_is_cut() {
    let dir = tempfile::tempdir().unwrap();
    let file = File::create_new(dir.path().join("f")).unwrap();
    let progress = Progress::new(8 * MIB);
    assert!(fill(&Shrinking(&file, &progress), &progress, 1, BLOCK).unwrap());
    assert_eq!(progress.written(), 4 * MIB);
    finish(&file, &progress).unwrap();
    assert_eq!(file.metadata().unwrap().len(), 2 * MIB);
}

#[test]
fn only_fat_gets_its_space_without_the_length_and_one_thread() {
    const EXT4_MAGIC: rustix::fs::FsWord = 0xef53;
    let threads = Layout::default().threads;
    assert_eq!(
        reservation(FAT_MAGIC, threads),
        (FallocateFlags::KEEP_SIZE, 1)
    );
    assert_eq!(
        reservation(EXT4_MAGIC, threads),
        (FallocateFlags::empty(), threads.get())
    );
}
