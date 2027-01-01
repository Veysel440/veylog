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
//! of a log of several gigabytes. Each chunk after them has one `Summary` per subgroup, or one per
//! subgroup and slice of time (below): how many records, the first and the last in the log, the
//! earliest and the latest. All of these merge without loss, so counts and times stay exact.
//!
//! The records are added to the summaries as they come (`Open`). Where that saves nothing, because
//! hardly any subgroup comes twice in a chunk, the next chunk is written record by record again and
//! summarized only when it is full, if that makes it smaller.
//!
//! - *Comparison and spikes* ask on which side of a moment, or in which minute, a record is. Both
//!   are known before reading (`Slices`): records on different sides are never in one summary, and
//!   the answers are the same as from the records. The comparison also asks how evenly the records
//!   came, in slices of a length that grows with the log (`burst_slice`).
//! - *Periodic errors* ask by the minute as well, and for the seconds at which a run of records
//!   starts and ends. A summary has the first and the last of its minute: pauses of less than a
//!   minute between runs are lost, longer ones are not.
//! - *The second pass* clusters the records again in their order, and that order is lost within a
//!   chunk: a summary stands where its first record stood. The result is the exact result for a log
//!   whose records traded places within a chunk. It is also the exact result for this log unless the
//!   chunk changes the clusters: until the first change every repeat of a message gives what its
//!   first record gave, so the change can only come from a first record, and those are in order.
//!
//! **The bound.** The summaries are kept under 32 MiB: past that, neighbouring chunks are merged, two
//! by two, then four by four... In the end every subgroup has one summary, with a comparison one for
//! each slice: at most about a hundred, and one more for every day if the point is a time of day. The
//! memory budget of the store (`butce`) bounds the number of subgroups. When a log goes back to an
//! earlier slice (two servers an hour apart write one file), its records join the summary that slice
//! already has, so going back and forth does not add summaries.
//! Without spikes and periodic errors the columns thus do not grow with the number of records any
//! more. With them they can grow with the number of minutes that have records, as the search for
//! spikes itself does.
//!
//! The columns can only be read from start to end; everything that needs them goes through them
//! once, from start to end, anyway.

use std::collections::HashMap;

use crate::datetime::TimePoint;

/// The longest record: 33 bits of subgroup and flag (5 bytes), 64 bits of time (10 bytes).
const LONGEST_RECORD: usize = 15;
/// The shortest summary: subgroup, count, first record and time.
const SHORTEST_SUMMARY: usize = 4;
const SECONDS_PER_DAY: i64 = 86_400;
/// A comparison counts the records in slices of so many seconds...
const BURST_SLICE: i64 = 900;
/// ...and in longer ones if the log has more than so many of them.
const BURST_SLICES: i64 = 96;

/// The length of the slices in which a comparison looks for bursts, in a log of so many seconds.
///
/// Every length is a multiple of the shorter ones, so a slice never crosses a border of longer
/// ones. That is why the slices can grow while the log is read.
pub fn burst_slice(seconds: i64) -> i64 {
    let mut length = BURST_SLICE;
    while seconds / length > BURST_SLICES {
        length *= 2;
    }
    length
}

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
    /// The second from which records belong to neither half, if the first one ends before `at`, a
    /// full time.
    pub gap: Option<i64>,
}

/// The borders that no summary crosses.
#[derive(Debug, Default, Clone, Copy)]
struct Borders {
    slices: Slices,
    /// The length of the slices of a comparison (`burst_slice`).
    burst: Option<i64>,
}

impl Borders {
    /// The borders in a log that is at least so many seconds long.
    fn new(slices: Slices, seconds: i64) -> Borders {
        Borders {
            slices,
            burst: slices.at.map(|_| burst_slice(seconds)),
        }
    }

    /// Equal for two times only if there is no border between them: no part of the sum gets smaller
    /// with time, so the sum stays the same only if all of them do.
    fn of(&self, time: i64) -> i64 {
        let slice = |length: Option<i64>| length.map_or(0, |length| time.div_euclid(length));
        let side = match self.slices.at {
            None => 0,
            Some(TimePoint::Full(point)) => {
                let past_gap = self.slices.gap.is_some_and(|start| time >= start);
                i64::from(time >= point.epoch_seconds()) + i64::from(past_gap)
            }
            Some(TimePoint::TimeOfDay {
                hour,
                minute,
                second,
            }) => {
                let point = i64::from(hour) * 3_600 + i64::from(minute) * 60 + i64::from(second);
                time.wrapping_sub(point).div_euclid(SECONDS_PER_DAY)
            }
        };
        slice(self.slices.every) + slice(self.burst) + side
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

    /// Adds a record that comes after all of them in the log.
    fn add_later(&mut self, number: usize, time: i64) {
        self.count += 1;
        if time >= self.max_time {
            (self.max_time, self.latest) = (time, number);
        } else if time < self.min_time {
            (self.min_time, self.earliest) = (time, number);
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
    chunks: Vec<Chunk>,
    count: usize,
    /// The time of the last record added: the next one is written as a difference from it.
    last_time: i64,
    /// Bytes in the chunks after the exact ones, without the one being filled; and at how many they
    /// are merged next.
    summarized: usize,
    merge_at: usize,
    /// The summaries being filled, if the records are not written one by one. They come after all of
    /// the chunks.
    open: Option<Open>,
}

/// A chunk of summaries that the records are added to as they come.
#[derive(Debug, Clone)]
struct Open {
    parts: Parts,
    borders: Borders,
    /// The slice of the last record.
    slice: i64,
    /// The number of the first record, the time of the one before it, and how many records there are.
    first: usize,
    time: i64,
    count: usize,
    /// It is full with so many records.
    most: usize,
}

impl Open {
    fn new(borders: Borders, chunk: usize, first: usize, time: i64) -> Open {
        Open {
            parts: Parts::new(chunk / SHORTEST_SUMMARY),
            borders,
            slice: borders.of(time),
            first,
            time,
            count: 0,
            most: chunk,
        }
    }

    /// Adds the record; false if there is no room for it. `last_time`: the time of the previous one.
    #[inline]
    fn add(&mut self, last_time: i64, time: i64, subgroup: u32) -> bool {
        if self.count == self.most {
            return false;
        }
        if time != last_time {
            self.slice = self.borders.of(time);
        }
        let number = self.first + self.count;
        self.count += 1;
        if let Some(summary) = self.parts.of(subgroup, self.slice) {
            summary.add_later(number, time);
            return true;
        }
        let record = Summary::of_record(number, time, subgroup);
        let added = self.parts.add(record, self.slice).is_some();
        self.count -= usize::from(!added);
        added
    }

    /// The summaries as a chunk. The memory is kept for the next one, which begins here.
    fn close(&mut self, last_time: i64, borders: Borders) -> Chunk {
        let chunk = self.parts.chunk(self.first, self.time);
        self.parts.clear();
        self.first += self.count;
        self.time = last_time;
        self.count = 0;
        self.borders = borders;
        self.slice = borders.of(last_time);
        chunk
    }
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
        if let Some(open) = &mut self.open {
            if open.add(self.last_time, time, subgroup) {
                self.last_time = time;
                self.count += 1;
                return;
            }
            self.close_open();
            return self.push(time, subgroup);
        }
        if (self.chunks.last()).is_none_or(|chunk| chunk.bytes.len() > self.room) {
            self.close_records();
            return self.push(time, subgroup);
        }
        let chunk = self.chunks.last_mut().expect("there is an open chunk");
        write_record(&mut chunk.bytes, &mut self.last_time, time, subgroup);
        self.count += 1;
    }

    /// The borders of the next summaries. The log is at least as long as the time from its first
    /// record to the last one.
    fn borders(&self, slices: Slices) -> Borders {
        let first = self.chunks.first().and_then(|chunk| chunk.iter().next());
        let seconds = first.map_or(0, |first| self.last_time.saturating_sub(first.min_time));
        Borders::new(slices, seconds)
    }

    /// The last chunk is full of records, or there is none yet: begins the next one. Summarizes the
    /// full one if it comes after the exact ones.
    #[cold]
    fn close_records(&mut self) {
        let Detail::Summaries(slices, sizes) = self.detail else {
            return self.begin_records(Sizes::default().chunk);
        };
        if self.chunks.len() < sizes.exact {
            return self.begin_records(sizes.chunk);
        }
        let borders = self.borders(slices);
        if self.chunks.len() > sizes.exact {
            let last = self.chunks.last_mut().expect("it is full");
            if let Some(summaries) = summarize(std::slice::from_ref(last), &borders) {
                *last = summaries;
            }
            let few = last.summaries && last.bytes.len() < self.count - last.first;
            self.last_summarized(&borders, sizes);
            if !few {
                return self.begin_records(sizes.chunk);
            }
        }
        self.open = Some(Open::new(borders, sizes.chunk, self.count, self.last_time));
    }

    /// The summaries being filled become a chunk. A record takes at least a byte: if they take more
    /// than that, the next chunk is of records.
    #[cold]
    fn close_open(&mut self) {
        let Detail::Summaries(slices, sizes) = self.detail else {
            return;
        };
        let borders = self.borders(slices);
        let Some(open) = &mut self.open else {
            return;
        };
        let records = open.count;
        let chunk = open.close(self.last_time, borders);
        let few = chunk.bytes.len() < records;
        self.chunks.push(chunk);
        self.last_summarized(&borders, sizes);
        if !few {
            self.open = None;
            self.begin_records(sizes.chunk);
        }
    }

    fn begin_records(&mut self, chunk_size: usize) {
        self.room = chunk_size - LONGEST_RECORD;
        // The first chunk grows as needed: a small log does not take 1 MiB
        let capacity = if self.chunks.is_empty() {
            0
        } else {
            chunk_size
        };
        self.chunks.push(Chunk {
            bytes: Vec::with_capacity(capacity),
            first: self.count,
            time: self.last_time,
            ..Chunk::default()
        });
    }

    /// The last chunk, after the exact ones, will not change any more.
    fn last_summarized(&mut self, borders: &Borders, sizes: Sizes) {
        self.summarized += self.chunks.last().map_or(0, |chunk| chunk.bytes.len());
        if self.summarized > self.merge_at {
            self.merge_chunks(borders, sizes);
        }
    }

    /// Merges neighbouring chunks after the exact ones, in ever larger groups, until half of the
    /// room is free. If that is not enough the room grows with what is left, so the time spent here
    /// stays proportional to the records.
    fn merge_chunks(&mut self, borders: &Borders, sizes: Sizes) {
        let mut chunks = self.chunks.split_off(sizes.exact);
        // Each minute has summaries of its own: larger groups have little more in common than two
        let largest = if borders.slices.every.is_some() {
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
                    _ => match summarize(&next, borders) {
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

    /// Bytes the chunks take in memory.
    #[cfg(test)]
    pub fn byte_count(&self) -> usize {
        self.chunks.iter().map(|chunk| chunk.bytes.len()).sum()
    }

    /// The records, those of a summarized chunk as summaries. The numbers of their first records
    /// increase.
    pub fn iter(&self) -> impl Iterator<Item = Summary> + '_ {
        let open = self.open.iter().flat_map(|open| &open.parts.summaries);
        self.chunks
            .iter()
            .flat_map(Chunk::iter)
            .chain(open.copied())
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
            let summaries = summarize_below(usize::MAX, &[chunk], &Borders::default());
            result.chunks.extend(summaries);
        }
        result
    }

    /// The same records with new subgroup numbers. Each chunk is freed once it has been read: there
    /// are never two copies in memory.
    pub fn renumber(mut self, mut number: impl FnMut(&Summary) -> u32) -> RecordColumns {
        if self.open.as_ref().is_some_and(|open| open.count > 0) {
            self.close_open();
        }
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

/// The chunks as one chunk of summaries; None if that would not be smaller.
fn summarize(chunks: &[Chunk], borders: &Borders) -> Option<Chunk> {
    let size = chunks.iter().map(|chunk| chunk.bytes.len()).sum();
    summarize_below(size, chunks, borders)
}

/// The chunks as one chunk of summaries; None if that would take `size` bytes or more.
fn summarize_below(size: usize, chunks: &[Chunk], borders: &Borders) -> Option<Chunk> {
    let mut parts = Parts::new(size.div_ceil(SHORTEST_SUMMARY));
    for chunk in chunks {
        if chunk.summaries {
            for records in chunk.iter() {
                let slice = borders.of(records.min_time);
                match parts.of(records.subgroup, slice) {
                    Some(summary) => summary.merge(&records),
                    None => parts.add(records, slice)?,
                }
            }
            continue;
        }
        // The slice is looked up only when the time changes
        let (bytes, mut pos) = (&chunk.bytes[..], 0);
        let (mut time, mut slice) = (chunk.time, borders.of(chunk.time));
        let mut number = chunk.first;
        while pos < bytes.len() {
            let head = read_leb128(bytes, &mut pos);
            if head & 1 == 1 {
                time = time.wrapping_add(zigzag_decode(read_leb128(bytes, &mut pos)));
                slice = borders.of(time);
            }
            let subgroup = subgroup_number(head >> 1);
            match parts.of(subgroup, slice) {
                Some(summary) => summary.add_later(number, time),
                None => parts.add(Summary::of_record(number, time, subgroup), slice)?,
            }
            number += 1;
        }
    }
    let chunk = parts.chunk(chunks[0].first, chunks[0].time);
    (chunk.bytes.len() < size).then_some(chunk)
}

/// Summaries being collected.
#[derive(Debug, Clone)]
struct Parts {
    /// With so many summaries nothing would be saved.
    most: usize,
    summaries: Vec<Summary>,
    /// The slice of each.
    slices: Vec<i64>,
    /// Subgroup → one more than the place of the summary its last record is in. A subgroup can have
    /// several, one for each slice.
    places: Vec<u32>,
    /// Subgroup and slice → place. Only from when a subgroup first goes back to an earlier slice:
    /// until then its last summary is that of its latest slice, and a later slice is a new one. A log
    /// in order thus pays nothing for it.
    by_slice: Option<HashMap<(u32, i64), u32>>,
}

impl Parts {
    fn new(most: usize) -> Parts {
        Parts {
            most,
            summaries: Vec::new(),
            slices: Vec::new(),
            places: Vec::new(),
            by_slice: None,
        }
    }

    /// Keeps the memory, but not that of `by_slice`: the next records may be in order again.
    fn clear(&mut self) {
        self.summaries.clear();
        self.slices.clear();
        self.places.fill(0);
        self.by_slice = None;
    }

    /// `first`, `time`: as in `Chunk`.
    fn chunk(&self, first: usize, time: i64) -> Chunk {
        let mut bytes = Vec::new();
        let mut previous = (first, time);
        for summary in &self.summaries {
            write_summary(&mut bytes, &mut previous, summary);
        }
        bytes.shrink_to_fit();
        Chunk {
            summaries: true,
            bytes,
            first,
            time,
        }
    }

    /// The summary of the subgroup in this slice.
    fn of(&mut self, subgroup: u32, slice: i64) -> Option<&mut Summary> {
        let mut place = self.places.get(subgroup as usize)?.checked_sub(1)? as usize;
        if self.slices[place] != slice {
            if self.by_slice.is_none() && slice > self.slices[place] {
                return None;
            }
            place = self.go_back(subgroup, slice)?;
        }
        Some(&mut self.summaries[place])
    }

    /// The place of the summary of the subgroup in this slice, which is not its last one. It becomes
    /// the last one.
    #[cold]
    fn go_back(&mut self, subgroup: u32, slice: i64) -> Option<usize> {
        let (summaries, slices) = (&self.summaries, &self.slices);
        let by_slice = self.by_slice.get_or_insert_with(|| {
            let keys = summaries.iter().zip(slices);
            keys.map(|(summary, &slice)| (summary.subgroup, slice))
                .zip(0..)
                .collect()
        });
        let place = *by_slice.get(&(subgroup, slice))?;
        self.places[subgroup as usize] = place + 1;
        Some(place as usize)
    }

    /// Begins a summary where `of` found none; None if there would be too many.
    fn add(&mut self, records: Summary, slice: i64) -> Option<()> {
        if self.summaries.len() + 1 >= self.most {
            return None;
        }
        let subgroup = records.subgroup as usize;
        if self.places.len() <= subgroup {
            self.places.resize(subgroup + 1, 0);
        }
        self.summaries.push(records);
        self.slices.push(slice);
        let end = u32::try_from(self.summaries.len()).ok()?;
        self.places[subgroup] = end;
        if let Some(by_slice) = &mut self.by_slice {
            by_slice.insert((records.subgroup, slice), end - 1);
        }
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

    /// The borders in the whole log.
    fn all_borders(records: &[(i64, u32)], slices: &Slices) -> Borders {
        let times = || records.iter().map(|&(time, _)| time);
        let seconds = times().max().unwrap() - times().min().unwrap();
        Borders::new(*slices, seconds)
    }

    /// Everything the summaries claim, checked against the records themselves: each subgroup and
    /// slice has the same count, first, earliest and latest record.
    fn check_summaries(columns: &RecordColumns, records: &[(i64, u32)], slices: &Slices) {
        use std::collections::BTreeMap;
        let borders = all_borders(records, slices);
        let total = |parts: &mut dyn Iterator<Item = Summary>| {
            let mut totals: BTreeMap<_, Summary> = BTreeMap::new();
            for part in parts {
                assert_eq!(borders.of(part.min_time), borders.of(part.max_time));
                (totals.entry((part.subgroup, borders.of(part.min_time))))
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
    fn burst_slices_double_with_the_log() {
        assert_eq!(burst_slice(0), 900);
        assert_eq!(burst_slice(97 * 900 - 1), 900);
        assert_eq!(burst_slice(97 * 900), 1_800);
        for seconds in (0..62).flat_map(|power| [(1_i64 << power) - 1, 1 << power]) {
            let length = burst_slice(seconds);
            assert!(seconds / length <= BURST_SLICES, "{seconds}");
            // No longer than needed, and every slice lies within one of the longer ones
            assert!(length == BURST_SLICE || seconds / (length / 2) > BURST_SLICES);
            assert_eq!(length % BURST_SLICE, 0);
            assert_eq!((length / BURST_SLICE).count_ones(), 1, "{length}");
        }
    }

    /// One number stands for the three places a time has: it is the same only if all of them are.
    #[test]
    fn the_sum_changes_at_every_border() {
        let mut state = 0x51ce_b0a7_1234_5679;
        let point = 1_761_350_007;
        let of_day = TimePoint::TimeOfDay {
            hour: 23,
            minute: 59,
            second: 58,
        };
        let full = TimePoint::Full(DateTime::from_epoch_seconds(point));
        let mut crossed = [0; 2];
        for (every, at, gap) in [
            (None, None, None),
            (Some(60), None, None),
            (Some(420), Some(full), None),
            (Some(420), Some(full), Some(point - 5_000)),
            (None, Some(of_day), None),
        ] {
            for seconds in [0, 100_000, 10_000_000] {
                let borders = Borders::new(Slices { every, at, gap }, seconds);
                let places = |time: i64| {
                    let day = |time: i64| (time + 2).div_euclid(SECONDS_PER_DAY);
                    let side = match at {
                        Some(TimePoint::Full(_)) if time >= point => 2,
                        Some(TimePoint::Full(_)) => {
                            i64::from(gap.is_some_and(|start| time >= start))
                        }
                        Some(_) => day(time),
                        None => 0,
                    };
                    let slice = every.map(|length| time.div_euclid(length));
                    (
                        slice,
                        borders.burst.map(|length| time.div_euclid(length)),
                        side,
                    )
                };
                for _ in 0..5_000 {
                    let time = point + random(&mut state, 400_000) as i64 - 200_000;
                    let reach = [3, 900, 100_000][random(&mut state, 3) as usize];
                    let later = time + random(&mut state, reach) as i64;
                    let same = places(time) == places(later);
                    assert_eq!(borders.of(time) == borders.of(later), same);
                    crossed[usize::from(same)] += 1;
                }
            }
        }
        assert!(crossed.iter().all(|&count| count > 5_000), "{crossed:?}");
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
        let full = Some(TimePoint::Full(point));
        for (every, at, gap) in [
            (None, None, None),
            (Some(60), None, None),
            (Some(86_400), Some(time_of_day), None),
            (None, Some(time_of_day), None),
            (None, full, None),
            (None, full, Some(point.epoch_seconds() - 9_000)),
        ] {
            for (subgroups, pace) in [(1, 5), (7, 400), (90, 2), (90, 9_000), (2_500, 30)] {
                let slices = Slices { every, at, gap };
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

    /// Hardly any subgroup comes twice, then few subgroups again: the records are written one by one
    /// only in between, and nothing is lost at the changes.
    #[test]
    fn records_are_written_only_where_summaries_save_nothing() {
        let sizes = Sizes {
            chunk: 400,
            exact: 2,
            summaries: 1 << 20,
        };
        let slices = Slices {
            every: Some(60),
            ..Slices::default()
        };
        let mut state = 0x0dd_ba11_cafe_f00d;
        let mut columns = RecordColumns::new(Detail::Summaries(slices, sizes));
        let mut records = Vec::new();
        let mut time = 1_761_300_000;
        for (subgroups, summarized) in [(5, true), (3_000, false), (5, true), (3_000, false)] {
            for _ in 0..5_000 {
                time += random(&mut state, 3) as i64 - i64::from(random(&mut state, 9) == 0);
                let subgroup = random(&mut state, subgroups) as u32;
                columns.push(time, subgroup);
                records.push((time, subgroup));
            }
            assert_eq!(columns.open.is_some(), summarized, "{subgroups}");
            // Never more than the records themselves: at most 5 bytes each here
            assert!(columns.byte_count() <= 5 * records.len());
            check_summaries(&columns, &records, &slices);
            // Written again, more records can still follow
            columns = columns.renumber(|part| part.subgroup);
            check_summaries(&columns, &records, &slices);
        }
        assert!(columns.chunks.iter().any(|chunk| chunk.summaries));
    }

    /// A comparison asks for slices, but for no more in a log of years than in one of days.
    #[test]
    fn a_comparison_of_a_long_log_does_not_take_more() {
        let sizes = Sizes {
            chunk: 1_000,
            exact: 4,
            summaries: 8_000,
        };
        for pace in [1, 60, 3_600] {
            let slices = Slices {
                at: Some(TimePoint::Full(DateTime::from_epoch_seconds(
                    1_761_300_000 + 100_000 * pace,
                ))),
                ..Slices::default()
            };
            let records: Vec<(i64, u32)> = (0..200_000)
                .map(|i| (1_761_300_000 + i * pace, (i % 20) as u32))
                .collect();
            let mut columns = RecordColumns::new(Detail::Summaries(slices, sizes));
            let mut most = 0;
            for &(time, subgroup) in &records {
                columns.push(time, subgroup);
                most = most.max(columns.byte_count());
            }
            // 20 subgroups in at most 98 slices, at most 12 bytes each: twice that is merged again
            assert!(most < 2 * 20 * 98 * 12, "{pace}: {most}");
            check_summaries(&columns, &records, &slices);
        }
    }

    /// Two servers an hour apart write one log in turn: every block of records goes back over a
    /// border or forward again. There are still summaries for the slices only, not for every block.
    #[test]
    fn times_that_go_back_and_forth_do_not_take_more() {
        let sizes = Sizes {
            chunk: 1_000,
            exact: 4,
            summaries: 8_000,
        };
        let point = TimePoint::Full(DateTime::from_epoch_seconds(1_761_305_000));
        for (every, at) in [(None, Some(point)), (Some(60), None)] {
            let slices = Slices {
                every,
                at,
                gap: None,
            };
            let most = |back: i64| {
                let records: Vec<(i64, u32)> = (0..200_000)
                    .map(|i| {
                        let block = i / 20;
                        let time = 1_761_300_000 + block - block % 2 * back;
                        (time, (i % 20) as u32)
                    })
                    .collect();
                let mut columns = RecordColumns::new(Detail::Summaries(slices, sizes));
                let mut most = 0;
                for (number, &(time, subgroup)) in records.iter().enumerate() {
                    columns.push(time, subgroup);
                    if number % 512 == 0 {
                        most = most.max(columns.iter().count());
                    }
                }
                check_summaries(&columns, &records, &slices);
                most
            };
            let (in_order, in_turn) = (most(0), most(3_600));
            // Each server has slices of its own
            assert!(in_turn < 3 * in_order, "{every:?}: {in_order}, {in_turn}");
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
                    // The summaries being filled have a limit of their own
                    let open = columns.open.as_ref();
                    let open = open.map_or(0, |open| open.parts.summaries.len());
                    assert!(open < sizes.chunk / SHORTEST_SUMMARY, "{subgroups}: {open}");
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

/// Bounded proofs, checked with Kani (`docs/KANI-DOGRULAMA.md`). They are not compiled otherwise.
#[cfg(kani)]
mod proofs {
    use super::*;
    use crate::datetime::DateTime;

    /// The seconds from the year 0 to the end of 9999: no log is longer.
    const LONGEST_LOG: i64 = 315_569_520_000;

    /// Any summary of the subgroup 7. The counts of three of them can be added.
    fn any_summary() -> Summary {
        let count = kani::any();
        kani::assume(count <= usize::MAX / 3);
        Summary {
            subgroup: 7,
            count,
            first: kani::any(),
            min_time: kani::any(),
            earliest: kani::any(),
            max_time: kani::any(),
            latest: kani::any(),
        }
    }

    fn merged(mut a: Summary, b: Summary) -> Summary {
        a.merge(&b);
        a
    }

    #[kani::proof]
    fn merge_is_commutative_and_keeps_the_count() {
        let (a, b) = (any_summary(), any_summary());
        let both = merged(a, b);
        assert_eq!(both, merged(b, a));
        assert_eq!(both.count, a.count + b.count);
        assert_eq!(both.subgroup, a.subgroup);
    }

    #[kani::proof]
    fn merge_is_associative() {
        let (a, b, c) = (any_summary(), any_summary(), any_summary());
        assert_eq!(merged(merged(a, b), c), merged(a, merged(b, c)));
    }

    /// For any records before it, as long as their numbers are smaller and their times in order.
    #[kani::proof]
    fn add_later_is_merge() {
        let before = any_summary();
        let (number, time) = (kani::any(), kani::any());
        kani::assume(before.first < number && before.earliest < number && before.latest < number);
        kani::assume(before.min_time <= before.max_time);
        kani::cover!(time == before.min_time && time < before.max_time);
        kani::cover!(time == before.max_time);
        let mut added = before;
        added.add_later(number, time);
        assert_eq!(added, merged(before, Summary::of_record(number, time, 7)));
    }

    #[kani::proof]
    fn zigzag_round_trip() {
        let n: i64 = kani::any();
        let code = zigzag_encode(n);
        assert_eq!(zigzag_decode(code), n);
        // Twice the absolute value, one less for a negative number
        assert_eq!(
            code,
            n.unsigned_abs()
                .wrapping_mul(2)
                .wrapping_sub(u64::from(n < 0))
        );
        let code = kani::any();
        assert_eq!(zigzag_encode(zigzag_decode(code)), code);
    }

    /// Every number: 1 to 10 bytes, no more than its bits need.
    #[kani::proof]
    #[kani::unwind(11)]
    fn leb128_round_trip() {
        let n: u64 = kani::any();
        let mut bytes = Vec::with_capacity(10);
        write_leb128(&mut bytes, n);
        let bits = (u64::BITS - n.leading_zeros()).max(1);
        assert_eq!(bytes.len(), bits.div_ceil(7) as usize);
        let mut pos = 0;
        assert_eq!(read_leb128(&bytes, &mut pos), n);
        assert_eq!(pos, bytes.len());
    }

    /// Writes a record after one at the time `before`, and reads it back.
    fn check_record(before: i64, time: i64, subgroup: u32) {
        let first: usize = kani::any();
        kani::assume(first < usize::MAX);
        let mut chunk = Chunk {
            summaries: false,
            bytes: Vec::with_capacity(LONGEST_RECORD),
            first,
            time: before,
        };
        let mut last_time = before;
        write_record(&mut chunk.bytes, &mut last_time, time, subgroup);
        assert_eq!(last_time, time);
        assert!(chunk.bytes.len() <= LONGEST_RECORD);
        let mut records = chunk.iter();
        assert_eq!(
            records.next(),
            Some(Summary::of_record(first, time, subgroup))
        );
        // Read to the end: there is no other record
        assert_eq!(records.pos, chunk.bytes.len());
    }

    /// Every time after every other one, the same second included. With any subgroup the proof did not
    /// finish: this one takes a byte, the next one all five.
    #[kani::proof]
    #[kani::unwind(11)]
    fn record_at_any_time_of_a_small_subgroup() {
        check_record(kani::any(), kani::any(), 3);
    }

    #[kani::proof]
    #[kani::unwind(11)]
    fn record_at_any_time_of_the_last_subgroup() {
        check_record(kani::any(), kani::any(), u32::MAX);
    }

    /// The shortest of 900, 1,800, 3,600... that divides the log into at most `BURST_SLICES` whole
    /// slices. A longer log thus never has a shorter length, and every length is a multiple of the
    /// shorter ones.
    #[kani::proof]
    #[kani::unwind(25)]
    fn burst_slice_is_the_shortest_that_is_enough() {
        let seconds = kani::any();
        kani::assume((-LONGEST_LOG..=LONGEST_LOG).contains(&seconds));
        let length = burst_slice(seconds);
        let doubled = (0..24).any(|power| length == BURST_SLICE << power);
        assert!(doubled);
        // `seconds / length <= BURST_SLICES`, without a division
        assert!(seconds < (BURST_SLICES + 1) * length);
        assert!(length == BURST_SLICE || seconds >= (BURST_SLICES + 1) * (length / 2));
    }

    /// `of` is equal for two times only if every part of it is. Times of 18 bits: a day and a half
    /// before and after 1970, so every kind of border is crossed. (Divisions of longer numbers take
    /// the solver too long.)
    fn check_borders(
        every: Option<i64>,
        burst: Option<i64>,
        at: Option<TimePoint>,
        gap: Option<i64>,
    ) {
        let borders = Borders {
            slices: Slices { every, at, gap },
            burst,
        };
        let time = i64::from(kani::any::<i32>() >> 14);
        let later = i64::from(kani::any::<i32>() >> 14);
        kani::assume(time <= later);
        let same = |length: Option<i64>| {
            length.is_none_or(|length| time.div_euclid(length) == later.div_euclid(length))
        };
        let same_side = match at {
            None => true,
            Some(TimePoint::Full(point)) => {
                let apart = |border: i64| time < border && border <= later;
                !apart(point.epoch_seconds()) && !gap.is_some_and(apart)
            }
            Some(TimePoint::TimeOfDay {
                hour,
                minute,
                second,
            }) => {
                let point = i64::from(hour) * 3_600 + i64::from(minute) * 60 + i64::from(second);
                (time - point).div_euclid(SECONDS_PER_DAY)
                    == (later - point).div_euclid(SECONDS_PER_DAY)
            }
        };
        let same_place = same(every) && same(burst) && same_side;
        kani::cover!(same_place && time < later);
        kani::cover!(!same_place);
        assert_eq!(borders.of(time) == borders.of(later), same_place);
    }

    #[kani::proof]
    fn borders_of_spikes() {
        check_borders(Some(300), None, None, None);
    }

    #[kani::proof]
    fn borders_of_a_moment() {
        let point = DateTime::from_parts(1970, 1, 1, 15, 30, 7);
        check_borders(None, Some(BURST_SLICE), point.map(TimePoint::Full), None);
    }

    #[kani::proof]
    fn borders_of_a_release() {
        let point = DateTime::from_parts(1970, 1, 1, 15, 30, 7);
        let at = point.map(TimePoint::Full);
        check_borders(None, Some(BURST_SLICE), at, Some(55_000));
    }

    #[kani::proof]
    fn borders_of_a_time_of_day() {
        let (hour, minute, second) = (kani::any(), kani::any(), kani::any());
        kani::assume(hour < 24 && minute < 60 && second < 60);
        let at = TimePoint::TimeOfDay {
            hour,
            minute,
            second,
        };
        check_borders(None, Some(BURST_SLICE), Some(at), None);
    }

    #[kani::proof]
    fn borders_of_everything() {
        let point = DateTime::from_parts(1970, 1, 1, 15, 30, 7);
        let at = point.map(TimePoint::Full);
        check_borders(Some(420), Some(BURST_SLICE), at, Some(55_000));
    }
}
