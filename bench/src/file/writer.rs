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

use std::{
    fs::File,
    io,
    num::NonZeroUsize,
    sync::{
        Mutex, PoisonError,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
    thread,
};

use rand_xoshiro::{
    Xoshiro256PlusPlus,
    rand_core::{Rng as _, SeedableRng as _},
};
use rustix::{
    fs::FallocateFlags,
    io::Errno,
    rand::{GetRandomFlags, getrandom},
};

use crate::test::MIB;

/// What the memory, the offset and the length of direct I/O are aligned to: enough for every drive
/// with sectors of 512 or 4096 bytes.
const ALIGNMENT: usize = 4096;
/// The number by which the kernel names FAT, `MSDOS_SUPER_MAGIC`.
const FAT_MAGIC: rustix::fs::FsWord = 0x4d44;

/// How a test file is written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Layout {
    /// How many threads make data and write it, each a block at a time.
    pub threads: NonZeroUsize,
    /// The size of a block, a multiple of 4096.
    pub block: NonZeroUsize,
}

impl Default for Layout {
    /// What reaches the speed of fio's own sequential write on the fastest drive measured
    /// (docs/internal/research/README.md, "The tests").
    fn default() -> Self {
        const THREADS: NonZeroUsize = NonZeroUsize::new(8).unwrap();
        const BLOCK: NonZeroUsize = NonZeroUsize::new(1 << 20).unwrap();
        Self {
            threads: THREADS,
            block: BLOCK,
        }
    }
}

/// What a write is told, and tells, while it runs on another thread.
#[derive(Debug)]
pub struct Progress {
    size: AtomicU64,
    written: AtomicU64,
    is_stopped: AtomicBool,
}

impl Progress {
    /// Of a file that is to have `size` bytes, whole MiB.
    #[must_use]
    pub const fn new(size: u64) -> Self {
        Self {
            size: AtomicU64::new(size - size % MIB),
            written: AtomicU64::new(0),
            is_stopped: AtomicBool::new(false),
        }
    }

    /// The bytes written so far.
    #[must_use]
    pub fn written(&self) -> u64 {
        self.written.load(Ordering::Acquire)
    }

    /// The size the file is going to have.
    #[must_use]
    pub fn size(&self) -> u64 {
        self.size.load(Ordering::Acquire)
    }

    /// Makes the file smaller than planned: `size` in whole MiB. It never becomes larger.
    pub fn shrink_to(&self, size: u64) {
        self.size.fetch_min(size - size % MIB, Ordering::AcqRel);
    }

    /// Ends the write: no request is submitted after the ones the drive already has.
    pub fn stop(&self) {
        self.is_stopped.store(true, Ordering::Release);
    }

    /// Counts `bytes` as written: for whoever writes the file.
    pub fn add(&self, bytes: u64) {
        self.written.fetch_add(bytes, Ordering::AcqRel);
    }

    /// Whether the write has to end.
    #[must_use]
    pub fn is_stopped(&self) -> bool {
        self.is_stopped.load(Ordering::Acquire)
    }
}

/// How a write ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Written {
    /// The bytes written: the size of the file, or more when it was made smaller on the way.
    pub bytes: u64,
    /// Whether the file is complete and synced. If not, the write was stopped.
    pub is_complete: bool,
}

/// A write that failed.
#[derive(Debug, thiserror::Error)]
#[error("cannot write the test file: {source}")]
pub struct WriteError {
    /// The bytes written before.
    pub written: u64,
    /// The error.
    pub source: io::Error,
}

/// What a block is written to.
trait Sink: Sync {
    /// Writes a part of `bytes` at `offset` and gives its length.
    fn write_at(&self, bytes: &[u8], offset: u64) -> io::Result<usize>;
}

impl Sink for File {
    fn write_at(&self, bytes: &[u8], offset: u64) -> io::Result<usize> {
        std::os::unix::fs::FileExt::write_at(self, bytes, offset)
    }
}

/// Makes the new, empty `file` `bytes` long without writing data to it. Where the filesystem cannot
/// reserve space, as exFAT, it only becomes that long.
///
/// # Errors
///
/// The system refused.
pub fn reserve(file: &File, bytes: u64) -> io::Result<()> {
    match rustix::fs::fallocate(file, FallocateFlags::empty(), 0, bytes) {
        Ok(()) => Ok(()),
        Err(Errno::OPNOTSUPP | Errno::NOSYS | Errno::INVAL) => file.set_len(bytes),
        Err(error) => Err(error.into()),
    }
}

/// Fills the new, empty `file`, open for direct I/O, with random data that does not compress, and
/// syncs it.
///
/// Every thread makes its own data and writes it, so neither the generator nor a drive that waits for
/// one request at a time is the limit. That needs a file whose space is reserved: without, the
/// filesystem takes one write at a time, and one thread writes the file in order.
///
/// # Errors
///
/// The first error of the drive or the filesystem, with what was written until then.
pub fn write(file: &File, progress: &Progress, layout: Layout) -> Result<Written, WriteError> {
    let fail = |source: io::Error| WriteError {
        written: progress.written(),
        source,
    };
    let file_system = rustix::fs::fstatfs(file).map_err(|error| fail(error.into()))?;
    let (flags, threads) = reservation(file_system.f_type, layout.threads);
    let threads = match rustix::fs::fallocate(file, flags, 0, progress.size()) {
        Ok(()) => threads,
        Err(Errno::OPNOTSUPP | Errno::NOSYS | Errno::INVAL) => 1,
        Err(error) => return Err(fail(error.into())),
    };
    let is_complete = fill(file, progress, threads, layout.block.get()).map_err(fail)?;
    if is_complete {
        finish(file, progress).map_err(fail)?;
    }
    Ok(Written {
        bytes: progress.written(),
        is_complete,
    })
}

/// How the space of a new file is reserved on the filesystem that the kernel numbers `file_system`, and
/// how many of `threads` can then write it.
const fn reservation(
    file_system: rustix::fs::FsWord,
    threads: NonZeroUsize,
) -> (FallocateFlags, usize) {
    if file_system == FAT_MAGIC {
        // A file that is made longer is filled with zeros there. The space alone costs nothing, and the
        // file then grows with what is written, in order.
        (FallocateFlags::KEEP_SIZE, 1)
    } else {
        (FallocateFlags::empty(), threads.get())
    }
}

/// Cuts what lies beyond the size the file was shrunk to, and syncs it.
fn finish(file: &File, progress: &Progress) -> io::Result<()> {
    file.set_len(progress.size())?;
    file.sync_all()
}

/// Writes the blocks in order of their offsets, on `threads` threads; whether all were written.
fn fill(sink: &impl Sink, progress: &Progress, threads: usize, block: usize) -> io::Result<bool> {
    let next = AtomicU64::new(0);
    let is_cut = AtomicBool::new(false);
    let failure: Mutex<Option<io::Error>> = Mutex::new(None);
    let seed = seed()?;
    let work = |thread: usize| {
        let mut random = Xoshiro256PlusPlus::from_seed(seed);
        // Each thread gets a part of the sequence that no other reaches.
        for _ in 0..thread {
            random.jump();
        }
        match write_blocks(sink, progress, &next, block, &mut random) {
            Ok(End::NothingLeft) => {}
            Ok(End::Stopped) => is_cut.store(true, Ordering::Release),
            Err(error) => {
                // The others end as well; what they are writing does not matter any more.
                progress.stop();
                failure
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .get_or_insert(error);
            }
        }
    };
    let work = &work;
    thread::scope(|scope| {
        for thread in 1..threads {
            // Fewer threads are slower, and enough.
            if let Err(error) = thread::Builder::new()
                .name("test-file".to_owned())
                .spawn_scoped(scope, move || work(thread))
            {
                tracing::warn!("A thread for the test file did not start: {error}");
                break;
            }
        }
        work(0);
    });
    match failure.into_inner().unwrap_or_else(PoisonError::into_inner) {
        Some(error) => Err(error),
        None => Ok(!is_cut.into_inner()),
    }
}

/// Why a thread ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum End {
    /// Every block was taken, and this thread wrote all of its own.
    NothingLeft,
    /// It was told to, with blocks or a part of its own still to write.
    Stopped,
}

fn write_blocks(
    sink: &impl Sink,
    progress: &Progress,
    next: &AtomicU64,
    block: usize,
    random: &mut Xoshiro256PlusPlus,
) -> io::Result<End> {
    let mut memory = vec![0; block + ALIGNMENT];
    let start = memory.as_ptr().align_offset(ALIGNMENT);
    let buffer = memory
        .get_mut(start..start + block)
        .ok_or_else(|| io::Error::other("no aligned memory"))?;
    loop {
        random.fill_bytes(buffer);
        if progress.is_stopped() {
            return Ok(if next.load(Ordering::Acquire) < progress.size() {
                End::Stopped
            } else {
                End::NothingLeft
            });
        }
        let offset = next.fetch_add(block as u64, Ordering::AcqRel);
        let left = progress.size().saturating_sub(offset);
        if left == 0 {
            return Ok(End::NothingLeft);
        }
        let length = usize::try_from(left).map_or(block, |left| left.min(block));
        if write_all_at(sink, progress, &buffer[..length], offset)? == End::Stopped {
            return Ok(End::Stopped);
        }
    }
}

/// Writes all of `bytes`. After a short write it goes on at the last boundary direct I/O can start
/// at.
fn write_all_at(
    sink: &impl Sink,
    progress: &Progress,
    bytes: &[u8],
    offset: u64,
) -> io::Result<End> {
    let mut done = 0;
    loop {
        match sink.write_at(&bytes[done..], offset + done as u64) {
            Ok(count) => {
                let whole = count - count % ALIGNMENT;
                if whole == 0 {
                    return Err(io::ErrorKind::WriteZero.into());
                }
                done += whole;
                progress.add(count as u64);
            }
            Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
            Err(error) => return Err(error),
        }
        if done >= bytes.len() {
            return Ok(End::NothingLeft);
        }
        if progress.is_stopped() {
            return Ok(End::Stopped);
        }
    }
}

fn seed() -> io::Result<[u8; 32]> {
    let mut seed = [0; 32];
    if getrandom(&mut seed, GetRandomFlags::empty())? != seed.len() {
        return Err(io::ErrorKind::UnexpectedEof.into());
    }
    Ok(seed)
}

#[cfg(test)]
mod tests;
