//! Record columns: the time and the subgroup of every record, compressed, and past a size only
//! their summaries.
//!
//! The second clustering pass, the comparison and spike detection must know each record's time
//! and subgroup. That is two numbers per record; stored plainly they would take 12 bytes (an
//! 8-byte time, a 4-byte subgroup number). The columns write them as variable-length integers
//! (LEB128):
//!
//! - The subgroup number comes first, shifted left by one bit. The low bit says whether the
//!   record is in the same second as the previous one (0) or a time difference follows (1).
//! - The time is written as the difference from the previous record's time (delta encoding),
//!   and only if it is not zero. It can also be negative (two processes writing at the same
//!   moment); zigzag encoding turns small negative numbers into small positive numbers too:
//!   0 → 0, −1 → 1, 1 → 2, −2 → 3...
//!
//! In LEB128 each byte carries 7 bits of the number; the top bit means "more follows". 300 →
//! `0b1_0101100 0b0_0000010`: first the low 7 bits (44), then the rest (2 × 128).
//!
//! A record thus takes 1 to 3 bytes. The bytes are kept in chunks of 1 MiB. A single growing
//! vector would be copied into one twice its size whenever it fills up, and both would be in
//! memory during the copy. A record is never split between two chunks.
//!
//! **Summaries.** One byte per record is still a gigabyte for a billion records, and no encoding
//! goes much lower: which of a hundred patterns comes next takes seven bits. But nobody needs the
//! records one by one that far into a log (`Detail::Summaries`; live watching does, its window can
//! start at any second). The first 64 chunks are kept as they are, the tens of millions of records
//! of a log of several gigabytes. Each chunk after them is replaced, once it is full, by one
//! `Summary` per subgroup: how many records, the first and the last in the log, the earliest and
//! the latest. All of these merge without loss, so counts and times stay exact.
//!
//! - *Comparison and spikes* ask on which side of a moment, or in which minute, a record is. Both
//!   are known before reading (`Slices`): records on different sides are never in one summary, and
//!   the answers are the same as from the records.
//! - *The second pass* clusters the records again in their order, and that order is lost within a
//!   chunk: a summary stands where its first record stood. The result is the exact result for a log
//!   whose records traded places within a chunk. It is also the exact result for this log unless the
//!   chunk changes the clusters: until the first change every repeat of a message gives what its
//!   first record gave, so the change can only come from a first record, and those are in order.
//!
//! **The bound.** The summaries are kept under 32 MiB: past that, neighbouring chunks are merged, two
//! by two, then four by four... In the end every subgroup has one summary, and the memory budget of
//! the store (`butce`) bounds the number of subgroups. Without spikes the columns thus do not grow
//! with the number of records any more. With spikes they can grow with the number of minutes that
//! have records, as spike detection itself does.
//!
//! The columns can only be read from start to end; everything that needs them goes through them
//! once, from start to end, anyway.

use std::iter::FlatMap;

use crate::datetime::TimePoint;

/// The longest record: 33 bits of subgroup and flag (5 bytes), 64 bits of time (10 bytes).
const LONGEST_RECORD: usize = 15;
/// The shortest summary: subgroup, count, first record and time.
const SHORTEST_SUMMARY: usize = 4;
const SECONDS_PER_DAY: i64 = 86_400;

/// How much the columns keep.
#[derive(Debug, Default, Clone, Copy)]
pub enum Detail {
    /// Every record, however many there are.
    #[default]
    EveryRecord,
    /// Past `Sizes::exact` chunks, summaries that never cross a slice.
    Summaries(Slices, Sizes),
}

/// The moments a report divides the log at: a summary has records of one side only.
#[derive(Debug, Default, Clone, Copy)]
pub struct Slices {
    /// The length of a spike slice, in seconds; slices are counted from 1970.
    pub every: Option<i64>,
    /// The comparison point. For a time of day the day is known only at the end of the log: the
    /// records are divided at that time of every day.
    pub at: Option<TimePoint>,
}

impl Slices {
    /// Equal for two times only if no slice border is between them.
    fn of(&self, time: i64) -> (i64, i64) {
        let side = match self.at {
            None => 0,
            Some(TimePoint::Full(point)) => i64::from(time >= point.epoch_seconds()),
            Some(TimePoint::TimeOfDay {
                hour,
                minute,
                second,
            }) => {
                let point = i64::from(hour) * 3_600 + i64::from(minute) * 60 + i64::from(second);
                time.wrapping_sub(point).div_euclid(SECONDS_PER_DAY)
            }
        };
        (self.every.map_or(0, |length| time.div_euclid(length)), side)
    }
}

/// The sizes of the columns, in bytes.
#[derive(Debug, Clone, Copy)]
pub struct Sizes {
    pub chunk: usize,
    /// So many chunks from the start keep every record.
    pub exact: usize,
    /// Past this, the chunks after the exact ones are merged.
    pub summaries: usize,
}

impl Default for Sizes {
    fn default() -> Sizes {
        Sizes {
            chunk: 1 << 20,
            exact: 64,
            summaries: 32 << 20,
        }
    }
}

/// Records of one subgroup: a single one, or some of a chunk. Records are numbered in the order they
/// were added.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Summary {
    pub subgroup: u32,
    pub count: usize,
    /// The first record.
    pub first: usize,
    /// The earliest time, and the first record that has it.
    pub min_time: i64,
    pub earliest: usize,
    /// The latest time, and the last record that has it.
    pub max_time: i64,
    pub latest: usize,
}

impl Summary {
    pub fn of_record(number: usize, time: i64, subgroup: u32) -> Summary {
        Summary {
            subgroup,
            count: 1,
            first: number,
            min_time: time,
            earliest: number,
            max_time: time,
            latest: number,
        }
    }

    /// Adds the records of the other summary. The order of the calls does not matter.
    pub fn merge(&mut self, other: &Summary) {
        self.count += other.count;
        self.first = self.first.min(other.first);
        (self.min_time, self.earliest) =
            (self.min_time, self.earliest).min((other.min_time, other.earliest));
        (self.max_time, self.latest) =
            (self.max_time, self.latest).max((other.max_time, other.latest));
    }
}

/// A part of the columns.
#[derive(Debug, Clone, Default)]
pub struct Chunk {
    /// Are there summaries in it, or records?
    summaries: bool,
    bytes: Vec<u8>,
    /// The number of the first record, and the time the first one is written as a difference from.
    first: usize,
    time: i64,
}

impl Chunk {
    fn iter(&self) -> ChunkIter<'_> {
        ChunkIter {
            chunk: self,
            pos: 0,
            number: self.first,
            time: self.time,
        }
    }
}

/// The times (seconds since 1970) and subgroup numbers of the records, in the order they were
/// added.
#[derive(Debug, Default, Clone)]
pub struct RecordColumns {
    detail: Detail,
    /// A record still fits in the last chunk if it has at most this many bytes.
    room: usize,
    /// None is empty.
    chunks: Vec<Chunk>,
    count: usize,
    /// The time of the last record added: the next one is written as a difference from it.
    last_time: i64,
    /// Bytes in the chunks after the exact ones, without the one being filled; and at how many they
    /// are merged next.
    summarized: usize,
    merge_at: usize,
}

impl RecordColumns {
    pub fn new(detail: Detail) -> RecordColumns {
        RecordColumns {
            detail,
            merge_at: match detail {
                Detail::EveryRecord => 0,
                Detail::Summaries(_, sizes) => sizes.summaries,
            },
            ..RecordColumns::default()
        }
    }

    /// Appends a record.
    pub fn push(&mut self, time: i64, subgroup: u32) {
        if (self.chunks.last()).is_none_or(|chunk| chunk.bytes.len() > self.room) {
            self.open_chunk();
        }
        let chunk = self.chunks.last_mut().expect("there is an open chunk");
        write_record(&mut chunk.bytes, &mut self.last_time, time, subgroup);
        self.count += 1;
    }

    #[cold]
    fn open_chunk(&mut self) {
        let chunk_size = match self.detail {
            Detail::EveryRecord => Sizes::default().chunk,
            Detail::Summaries(_, sizes) => sizes.chunk,
        };
        self.room = chunk_size - LONGEST_RECORD;
        // The first chunk grows as needed: a small log does not take 1 MiB
        let capacity = if self.chunks.is_empty() {
            0
        } else {
            chunk_size
        };
        let bytes = self
            .close_chunk()
            .unwrap_or_else(|| Vec::with_capacity(capacity));
        self.chunks.push(Chunk {
            bytes,
            first: self.count,
            time: self.last_time,
            ..Chunk::default()
        });
    }

    /// The last chunk is full: summarizes it if it comes after the exact ones. Returns its memory for
    /// the next chunk if it is not needed any more.
    fn close_chunk(&mut self) -> Option<Vec<u8>> {
        let Detail::Summaries(slices, sizes) = self.detail else {
            return None;
        };
        if self.chunks.len() <= sizes.exact {
            return None;
        }
        let last = self.chunks.last_mut()?;
        let mut memory = None;
        if let Some(summarized) = summarize(std::slice::from_ref(last), &slices) {
            let mut bytes = std::mem::replace(last, summarized).bytes;
            bytes.clear();
            memory = Some(bytes);
        }
        self.summarized += last.bytes.len();
        if self.summarized > self.merge_at {
            self.merge_chunks(&slices, sizes);
        }
        memory
    }

    /// Merges neighbouring chunks after the exact ones, in ever larger groups, until half of the
    /// room is free. If that is not enough the room grows with what is left, so the time spent here
    /// stays proportional to the records.
    fn merge_chunks(&mut self, slices: &Slices, sizes: Sizes) {
        let mut chunks = self.chunks.split_off(sizes.exact);
        // Each minute has summaries of its own: larger groups have little more in common than two
        let largest = if slices.every.is_some() {
            2
        } else {
            chunks.len()
        };
        let mut group = 1;
        while self.summarized > sizes.summaries / 2 && group < largest {
            group *= 2;
            let mut merged = Vec::with_capacity(chunks.len().div_ceil(2));
            let mut rest = chunks.into_iter();
            loop {
                let mut next: Vec<Chunk> = rest.by_ref().take(group).collect();
                match next.len() {
                    0 => break,
                    1 => merged.append(&mut next),
                    _ => match summarize(&next, slices) {
                        Some(chunk) => merged.push(chunk),
                        None => merged.append(&mut next),
                    },
                }
            }
            chunks = merged;
            self.summarized = chunks.iter().map(|chunk| chunk.bytes.len()).sum();
        }
        self.merge_at = sizes.summaries.max(2 * self.summarized);
        self.chunks.append(&mut chunks);
    }

    /// Number of records.
    pub fn len(&self) -> usize {
        self.count
    }

    /// Bytes the columns take in memory.
    #[cfg(test)]
    pub fn byte_count(&self) -> usize {
        self.chunks.iter().map(|chunk| chunk.bytes.len()).sum()
    }

    /// The records, those of a summarized chunk as summaries. The numbers of their first records
    /// increase.
    pub fn iter(&self) -> ColumnsIter<'_> {
        self.chunks.iter().flat_map(Chunk::iter)
    }

    /// The records one by one, in the order they were added: (time, subgroup). Only for columns that
    /// keep every record.
    pub fn records(&self) -> impl Iterator<Item = (i64, u32)> + '_ {
        self.iter().map(|record| {
            assert_eq!(record.count, 1, "the columns keep every record");
            (record.min_time, record.subgroup)
        })
    }

    /// The same records, every `count` of them summarized even if that takes more bytes.
    #[cfg(test)]
    pub fn summarized_by(&self, count: usize) -> RecordColumns {
        let records: Vec<(i64, u32)> = self.records().collect();
        let mut result = RecordColumns::default();
        for part in records.chunks(count) {
            let mut columns = RecordColumns::default();
            for &(time, subgroup) in part {
                columns.push(time, subgroup);
            }
            let mut chunk = columns.chunks.remove(0);
            assert!(columns.chunks.is_empty(), "small enough for one chunk");
            chunk.first = result.count;
            result.count += part.len();
            let summaries = summarize_below(usize::MAX, &[chunk], &Slices::default());
            result.chunks.extend(summaries);
        }
        result
    }

    /// The same records with new subgroup numbers. Each chunk is freed once it has been read: there
    /// are never two copies in memory.
    pub fn renumber(self, mut number: impl FnMut(&Summary) -> u32) -> RecordColumns {
        let chunks = (self.chunks.into_iter())
            .map(|old| {
                let mut bytes = Vec::with_capacity(old.bytes.len());
                let mut time = old.time;
                let mut previous = (old.first, old.time);
                for records in old.iter() {
                    let subgroup = number(&records);
                    if old.summaries {
                        let records = Summary {
                            subgroup,
                            ..records
                        };
                        write_summary(&mut bytes, &mut previous, &records);
                    } else {
                        write_record(&mut bytes, &mut time, records.min_time, subgroup);
                    }
                }
                Chunk { bytes, ..old }
            })
            .collect();
        RecordColumns { chunks, ..self }
    }
}

/// Reads the columns from start to end.
pub type ColumnsIter<'a> =
    FlatMap<std::slice::Iter<'a, Chunk>, ChunkIter<'a>, fn(&'a Chunk) -> ChunkIter<'a>>;

/// The chunks as one chunk of summaries; None if that would not be smaller.
fn summarize(chunks: &[Chunk], slices: &Slices) -> Option<Chunk> {
    let size = chunks.iter().map(|chunk| chunk.bytes.len()).sum();
    summarize_below(size, chunks, slices)
}

/// The chunks as one chunk of summaries; None if that would take `size` bytes or more.
fn summarize_below(size: usize, chunks: &[Chunk], slices: &Slices) -> Option<Chunk> {
    let mut parts = Parts {
        most: size.div_ceil(SHORTEST_SUMMARY),
        summaries: Vec::new(),
        slices: Vec::new(),
        places: Vec::new(),
    };
    for chunk in chunks {
        if chunk.summaries {
            for records in chunk.iter() {
                match parts.of(records.subgroup, slices.of(records.min_time)) {
                    Some(summary) => summary.merge(&records),
                    None => parts.add(records, slices.of(records.min_time))?,
                }
            }
            continue;
        }
        // Every record of the log goes through here, so the least is done for each: the slice is
        // looked up when the time changes, and records only get later in the log
        let (bytes, mut pos) = (&chunk.bytes[..], 0);
        let (mut time, mut slice) = (chunk.time, slices.of(chunk.time));
        let mut number = chunk.first;
        while pos < bytes.len() {
            let head = read_leb128(bytes, &mut pos);
            if head & 1 == 1 {
                time = time.wrapping_add(zigzag_decode(read_leb128(bytes, &mut pos)));
                slice = slices.of(time);
            }
            let subgroup = subgroup_number(head >> 1);
            match parts.of(subgroup, slice) {
                Some(summary) => {
                    summary.count += 1;
                    if time >= summary.max_time {
                        (summary.max_time, summary.latest) = (time, number);
                    } else if time < summary.min_time {
                        (summary.min_time, summary.earliest) = (time, number);
                    }
                }
                None => parts.add(Summary::of_record(number, time, subgroup), slice)?,
            }
            number += 1;
        }
    }
    let summaries = parts.summaries;
    let (first, time) = (chunks[0].first, chunks[0].time);
    let mut bytes = Vec::new();
    let mut previous = (first, time);
    for summary in &summaries {
        write_summary(&mut bytes, &mut previous, summary);
    }
    if bytes.len() >= size {
        return None;
    }
    bytes.shrink_to_fit();
    Some(Chunk {
        summaries: true,
        bytes,
        first,
        time,
    })
}

/// The summaries that `summarize` collects.
struct Parts {
    /// With so many summaries nothing would be saved.
    most: usize,
    summaries: Vec<Summary>,
    /// The slice of each.
    slices: Vec<(i64, i64)>,
    /// Subgroup → one more than the place of its last summary. A subgroup can have several: one for
    /// each slice, and one more when the log goes back to an earlier slice.
    places: Vec<u32>,
}

impl Parts {
    /// The last summary of the subgroup, if it is of this slice.
    fn of(&mut self, subgroup: u32, slice: (i64, i64)) -> Option<&mut Summary> {
        let place = self.places.get(subgroup as usize)?.checked_sub(1)? as usize;
        if self.slices[place] != slice {
            return None;
        }
        Some(&mut self.summaries[place])
    }

    /// Begins a summary; None if there would be too many.
    fn add(&mut self, records: Summary, slice: (i64, i64)) -> Option<()> {
        if self.summaries.len() + 1 >= self.most {
            return None;
        }
        let subgroup = records.subgroup as usize;
        if self.places.len() <= subgroup {
            self.places.resize(subgroup + 1, 0);
        }
        self.summaries.push(records);
        self.slices.push(slice);
        self.places[subgroup] = u32::try_from(self.summaries.len()).ok()?;
        Some(())
    }
}

/// An iterator that reads a chunk from start to end.
pub struct ChunkIter<'a> {
    chunk: &'a Chunk,
    pos: usize,
    /// The number and the time the next one is written with: in a chunk of records the next record's
    /// number and the previous one's time, in a chunk of summaries the first record and the earliest
    /// time of the previous summary.
    number: usize,
    time: i64,
}

impl Iterator for ChunkIter<'_> {
    type Item = Summary;

    fn next(&mut self) -> Option<Summary> {
        let (bytes, pos) = (&self.chunk.bytes[..], &mut self.pos);
        if *pos == bytes.len() {
            return None;
        }
        if self.chunk.summaries {
            return Some(read_summary(bytes, pos, &mut self.number, &mut self.time));
        }
        let head = read_leb128(bytes, pos);
        if head & 1 == 1 {
            self.time = (self.time).wrapping_add(zigzag_decode(read_leb128(bytes, pos)));
        }
        self.number += 1;
        Some(Summary::of_record(
            self.number - 1,
            self.time,
            subgroup_number(head >> 1),
        ))
    }
}

/// Writes a record. `last_time`: the previous record's time; it becomes this record's.
fn write_record(bytes: &mut Vec<u8>, last_time: &mut i64, time: i64, subgroup: u32) {
    // `wrapping_sub`: no panic on overflow. Record times have four-digit years (±3·10¹¹ s), so
    // there is no overflow; even if there were, `wrapping_add` gives the same number back when
    // reading.
    let difference = time.wrapping_sub(*last_time);
    write_leb128(bytes, u64::from(subgroup) << 1 | u64::from(difference != 0));
    if difference != 0 {
        write_leb128(bytes, zigzag_encode(difference));
    }
    *last_time = time;
}

/// Writes a summary. `previous`: the first record and the earliest time of the previous summary;
/// they become this one's. The rest is left out for a single record.
fn write_summary(bytes: &mut Vec<u8>, previous: &mut (usize, i64), summary: &Summary) {
    write_leb128(bytes, u64::from(summary.subgroup));
    write_leb128(bytes, summary.count as u64);
    write_leb128(bytes, (summary.first - previous.0) as u64);
    let difference = summary.min_time.wrapping_sub(previous.1);
    write_leb128(bytes, zigzag_encode(difference));
    *previous = (summary.first, summary.min_time);
    if summary.count > 1 {
        write_leb128(bytes, (summary.earliest - summary.first) as u64);
        write_leb128(bytes, (summary.latest - summary.first) as u64);
        let range = summary.max_time.wrapping_sub(summary.min_time);
        write_leb128(bytes, range as u64);
    }
}

/// Reads the summary at `pos` and moves `pos` past it; `first` and `time` as in `write_summary`.
fn read_summary(bytes: &[u8], pos: &mut usize, first: &mut usize, time: &mut i64) -> Summary {
    let mut next = || read_leb128(bytes, pos);
    let subgroup = subgroup_number(next());
    let count = next() as usize;
    *first += next() as usize;
    *time = time.wrapping_add(zigzag_decode(next()));
    let mut summary = Summary::of_record(*first, *time, subgroup);
    if count > 1 {
        summary.count = count;
        summary.earliest += next() as usize;
        summary.latest += next() as usize;
        summary.max_time = time.wrapping_add(next() as i64);
    }
    summary
}

fn subgroup_number(number: u64) -> u32 {
    u32::try_from(number).expect("the subgroup number was written as a u32")
}

/// Zigzag: turns a signed number into an unsigned number that stays small while the absolute
/// value is small. `n >> 63` is a mask whose bits are all 1 for a negative number and all 0 for
/// a positive one.
fn zigzag_encode(n: i64) -> u64 {
    ((n << 1) ^ (n >> 63)) as u64
}

fn zigzag_decode(n: u64) -> i64 {
    ((n >> 1) as i64) ^ -((n & 1) as i64)
}

/// Writes the number as LEB128: starting from the low 7 bits, 7 bits per byte.
fn write_leb128(bytes: &mut Vec<u8>, mut n: u64) {
    while n >= 0x80 {
        bytes.push((n as u8) | 0x80);
        n >>= 7;
    }
    bytes.push(n as u8);
}

/// Reads the LEB128 number at `pos` and moves `pos` past it. The bytes are as `write_leb128`
/// wrote them.
fn read_leb128(bytes: &[u8], pos: &mut usize) -> u64 {
    let mut n = 0;
    let mut shift = 0;
    loop {
        let byte = bytes[*pos];
        *pos += 1;
        n |= u64::from(byte & 0x7f) << shift;
        if byte < 0x80 {
            return n;
        }
        shift += 7;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::datetime::DateTime;

    #[test]
    fn zigzag_keeps_small_numbers_small() {
        let pairs = [
            (0, 0),
            (-1, 1),
            (1, 2),
            (-2, 3),
            (2, 4),
            (63, 126),
            (-64, 127),
        ];
        for (n, code) in pairs {
            assert_eq!(zigzag_encode(n), code, "{n}");
            assert_eq!(zigzag_decode(code), n, "{code}");
        }
        for n in [i64::MIN, i64::MAX, i64::MIN + 1, -1_000_000_007, 1 << 40] {
            assert_eq!(zigzag_decode(zigzag_encode(n)), n, "{n}");
        }
    }

    #[test]
    fn leb128_byte_counts() {
        for (n, expected) in [
            (0, vec![0]),
            (1, vec![1]),
            (127, vec![0x7f]),
            (128, vec![0x80, 1]),
            (300, vec![0b1010_1100, 0b10]),
            (16_383, vec![0xff, 0x7f]),
            (16_384, vec![0x80, 0x80, 1]),
        ] {
            let mut bytes = Vec::new();
            write_leb128(&mut bytes, n);
            assert_eq!(bytes, expected, "{n}");
            let mut pos = 0;
            assert_eq!(read_leb128(&bytes, &mut pos), n);
            assert_eq!(pos, bytes.len());
        }
        // The largest number takes 10 bytes
        let mut bytes = Vec::new();
        write_leb128(&mut bytes, u64::MAX);
        assert_eq!(bytes.len(), 10);
        assert_eq!(read_leb128(&bytes, &mut 0), u64::MAX);
    }

    /// Pseudo-random numbers (xorshift).
    fn random(state: &mut u64, limit: u64) -> u64 {
        *state ^= *state << 13;
        *state ^= *state >> 7;
        *state ^= *state << 17;
        (*state >> 20) % limit
    }

    fn filled(detail: Detail, records: &[(i64, u32)]) -> RecordColumns {
        let mut columns = RecordColumns::new(detail);
        for &(time, subgroup) in records {
            columns.push(time, subgroup);
        }
        assert_eq!(columns.len(), records.len());
        columns
    }

    #[test]
    fn records_read_back_as_added() {
        // In order, going back, in the same second and far apart; small and large subgroups
        let mut records = vec![
            (1_761_300_000, 0),
            (1_761_300_000, 1),
            (1_761_300_007, 0),
            (1_761_299_990, 127),
            (1_761_299_991, 128),
            (-62_167_219_200, 5),
            (253_402_300_799, u32::MAX),
            (0, 3),
        ];
        // Thousands more pseudo-random records, to exercise the edge cases
        let mut state = 0x9e37_79b9_7f4a_7c15;
        for _ in 0..5_000 {
            let time = 1_761_300_000 + random(&mut state, 7_200) as i64 - 3_600;
            records.push((time, random(&mut state, 3_000) as u32));
        }
        let columns = filled(Detail::EveryRecord, &records);
        assert!(columns.records().eq(records.iter().copied()));
        for (number, record) in columns.iter().enumerate() {
            let (time, subgroup) = records[number];
            assert_eq!(record, Summary::of_record(number, time, subgroup));
        }
        let renumbered = columns.renumber(|record| record.subgroup / 2 + 7);
        let expected = records.iter().map(|&(time, no)| (time, no / 2 + 7));
        assert!(renumbered.records().eq(expected));
    }

    #[test]
    fn records_read_back_across_chunks() {
        // Records of 1 to 15 bytes, enough of them to fill several chunks
        let records: Vec<(i64, u32)> = (0..600_000_u32)
            .map(|i| match i % 5 {
                0 => (i64::from(i), i % 64),
                1 => (i64::from(i) - 1, u32::MAX - i),
                2 => (i64::MIN + i64::from(i), i),
                3 => (i64::MAX - i64::from(i), 3),
                _ => (253_402_300_799, i % 9_000),
            })
            .collect();
        let columns = filled(Detail::EveryRecord, &records);
        assert!(columns.chunks.len() > 3, "{}", columns.chunks.len());
        let size = Sizes::default().chunk;
        let (last, full) = columns.chunks.split_last().unwrap();
        assert!(!last.bytes.is_empty());
        for chunk in full {
            assert!(chunk.bytes.len() > size - LONGEST_RECORD);
            // Full, and never grown past a chunk
            assert_eq!(chunk.bytes.capacity(), size);
        }
        assert!(columns.records().eq(records.iter().copied()));
        assert!(columns.renumber(|r| r.subgroup).records().eq(records));
    }

    #[test]
    fn a_small_log_does_not_take_a_whole_chunk() {
        let mut columns = RecordColumns::default();
        columns.push(1_761_300_000, 0);
        assert!(columns.chunks[0].bytes.capacity() < 64);
    }

    #[test]
    fn one_byte_per_record_in_the_same_second() {
        // The first record's time is a difference from 1970: 5 bytes
        const FIRST: usize = 5;
        let bytes = |records: Vec<(i64, u32)>| filled(Detail::default(), &records).byte_count();
        // 200 records per second: only the first record of a second carries a time difference
        let dense = |i: u32| (1_761_300_000 + i64::from(i / 200), i % 64);
        assert_eq!(bytes((0..10_000).map(dense).collect()), 10_000 + FIRST + 49);
        // From subgroup 64 on, two bytes: no more than with a byte for the zero difference
        let later = |i: u32| (1_761_300_000, 64 + i % 8_000);
        assert_eq!(bytes((0..10_000).map(later).collect()), 2 * 10_000 + FIRST);
        // A second between every two records: the difference takes a byte
        let sparse = |i: u32| (1_761_300_000 + i64::from(i), i % 64);
        assert_eq!(
            bytes((0..10_000).map(sparse).collect()),
            2 * 10_000 + FIRST - 1
        );
    }

    #[test]
    fn empty_columns() {
        let columns = RecordColumns::default();
        assert_eq!(columns.len(), 0);
        assert_eq!(columns.iter().next(), None);
        assert_eq!(columns.renumber(|_| 0).iter().next(), None);
    }

    /// Everything the summaries claim, checked against the records themselves: each subgroup and
    /// slice has the same count, first, earliest and latest record.
    fn check_summaries(columns: &RecordColumns, records: &[(i64, u32)], slices: &Slices) {
        use std::collections::BTreeMap;
        let total = |parts: &mut dyn Iterator<Item = Summary>| {
            let mut totals: BTreeMap<_, Summary> = BTreeMap::new();
            for part in parts {
                assert_eq!(slices.of(part.min_time), slices.of(part.max_time));
                (totals.entry((part.subgroup, slices.of(part.min_time))))
                    .and_modify(|total| total.merge(&part))
                    .or_insert(part);
            }
            totals
        };
        let each =
            |(number, &(time, no)): (usize, &(i64, u32))| Summary::of_record(number, time, no);
        assert_eq!(
            total(&mut columns.iter()),
            total(&mut records.iter().enumerate().map(each))
        );
        let firsts: Vec<usize> = columns.iter().map(|part| part.first).collect();
        assert!(firsts.is_sorted_by(|a, b| a < b), "in the order of the log");
    }

    #[test]
    fn summaries_lose_nothing_but_the_order() {
        let point = DateTime::from_epoch_seconds(1_761_350_000);
        let time_of_day = TimePoint::TimeOfDay {
            hour: 15,
            minute: 30,
            second: 7,
        };
        let sizes = Sizes {
            chunk: 400,
            exact: 3,
            summaries: 3_000,
        };
        let mut state = 0x1234_5678_9abc_def1;
        for (every, at) in [
            (None, None),
            (Some(60), None),
            (Some(86_400), Some(time_of_day)),
            (None, Some(time_of_day)),
            (None, Some(TimePoint::Full(point))),
        ] {
            for (subgroups, pace) in [(1, 5), (7, 400), (90, 2), (90, 9_000), (2_500, 30)] {
                let slices = Slices { every, at };
                let mut time = 1_761_300_000;
                let records: Vec<(i64, u32)> = (0..20_000)
                    .map(|_| {
                        // Now and then back: two processes write one log
                        time += random(&mut state, pace) as i64 - pace as i64 / 5;
                        (time, random(&mut state, subgroups) as u32)
                    })
                    .collect();
                let columns = filled(Detail::Summaries(slices, sizes), &records);
                check_summaries(&columns, &records, &slices);
                // The first chunks keep every record
                let exact: usize = columns.chunks[3].first;
                assert!(exact > 300, "{exact}");
                assert!(columns.chunks[..3].iter().all(|chunk| !chunk.summaries));
                let start = columns.iter().take(exact);
                assert!(
                    start
                        .map(|r| (r.min_time, r.subgroup))
                        .eq(records[..exact].to_vec())
                );

                let halved: Vec<(i64, u32)> =
                    (records.iter().map(|&(time, no)| (time, no / 2))).collect();
                let renumbered = columns.renumber(|part| part.subgroup / 2);
                assert_eq!(renumbered.len(), records.len());
                check_summaries(&renumbered, &halved, &slices);
            }
        }
    }

    #[test]
    fn summaries_do_not_grow_with_the_records() {
        let sizes = Sizes {
            chunk: 1_000,
            exact: 4,
            summaries: 8_000,
        };
        let detail = Detail::Summaries(Slices::default(), sizes);
        // Few subgroups; and so many that a chunk has none twice, in turn: the worst case, in which
        // a chunk alone cannot be made smaller
        for (subgroups, limit) in [(120, 13_000), (2_000, 60_000)] {
            let mut columns = RecordColumns::new(detail);
            let mut most = 0;
            for i in 0..2_000_000_u32 {
                columns.push(1_761_300_000 + i64::from(i / 4), i % subgroups);
                if i % 512 == 0 {
                    most = most.max(columns.byte_count());
                }
            }
            assert!(most < limit, "{subgroups}: {most}");
            assert_eq!(
                columns.iter().map(|part| part.count).sum::<usize>(),
                2_000_000
            );
        }
    }
}
