//! Disposable RDC catalogue. Positions are in source sort order, never score IDs.
//! Each page and each deferred media record is independently checksummed.
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, HashMap},
    fs::File,
    io::{self, BufWriter, Read, Seek, SeekFrom, Write},
    path::Path,
    sync::Mutex,
};

pub const PAGE: usize = 128;
const MAGIC: &[u8; 8] = b"RDCcat02";
const HEADER: u64 = 64;
const MAX_BLOCK: u64 = 256 << 20;
pub type Text = [String; 4];

fn invalid() -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, "Invalid RDC catalogue")
}

#[derive(Clone, Copy, Serialize, Deserialize)]
pub struct Block(u64, u64, [u8; 8]);

fn digest(data: &[u8]) -> [u8; 8] {
    blake3::hash(data).as_bytes()[..8].try_into().unwrap()
}

impl Block {
    fn read(self, file: &mut File, limit: u64) -> io::Result<Vec<u8>> {
        let Self(start, size, hash) = self;
        if start < HEADER
            || size > MAX_BLOCK
            || start.checked_add(size).is_none_or(|end| end > limit)
        {
            return Err(invalid());
        }
        file.seek(SeekFrom::Start(start))?;
        let mut bytes = vec![0; size as usize];
        file.read_exact(&mut bytes)?;
        if digest(&bytes) != hash {
            return Err(invalid());
        }
        Ok(bytes)
    }
}

#[derive(Serialize, Deserialize)]
struct Document {
    text: Text,
    // Adjacent difficulties with the same four fields share a run.
    runs: Vec<(u32, u32)>,
}
#[derive(Default)]
struct Directory {
    count: u32,
    docs: Vec<Document>,
    grams: BTreeMap<u32, Vec<u32>>,
}

fn grams(s: &str) -> impl Iterator<Item = u32> + '_ {
    s.as_bytes()
        .windows(3)
        .map(|w| u32::from_be_bytes([0, w[0], w[1], w[2]]))
}

pub struct Writer {
    file: BufWriter<tempfile::NamedTempFile>,
    end: u64,
    dir: Directory,
    keys: HashMap<Text, u32>,
    page: Vec<u8>,
    pages: Vec<Block>,
    previous: Option<u32>,
}

impl Writer {
    pub fn new(folder: &Path) -> io::Result<Self> {
        let mut file =
            BufWriter::with_capacity(256 * 1024, tempfile::NamedTempFile::new_in(folder)?);
        file.write_all(&[0; HEADER as usize])?;
        Ok(Self {
            file,
            end: HEADER,
            dir: Directory::default(),
            keys: HashMap::new(),
            page: vec![],
            pages: vec![],
            previous: None,
        })
    }
    pub fn block(&mut self, data: &[u8]) -> io::Result<Block> {
        let size = data.len() as u64;
        if size > MAX_BLOCK {
            return Err(invalid());
        }
        let block = Block(self.end, size, digest(data));
        self.file.write_all(data)?;
        self.end += size;
        Ok(block)
    }
    pub fn push(&mut self, fields: &Text, data: &[u8]) -> io::Result<()> {
        let index = self.dir.count;
        self.dir.count = index.checked_add(1).ok_or_else(invalid)?;
        let id = if let Some(id) = self.keys.get(fields) {
            *id
        } else {
            let id = self.dir.docs.len() as u32;
            for field in fields {
                for gram in grams(&field.to_lowercase()) {
                    let list = self.dir.grams.entry(gram).or_default();
                    if list.last() != Some(&id) {
                        list.push(id);
                    }
                }
            }
            self.dir.docs.push(Document {
                text: fields.clone(),
                runs: vec![],
            });
            self.keys.insert(fields.clone(), id);
            id
        };
        let runs = &mut self.dir.docs[id as usize].runs;
        match runs.last_mut() {
            Some((_, end)) if *end == index => *end += 1,
            _ => runs.push((index, index + 1)),
        }
        // Pages are self-contained. Adjacent equal fields repeat only their length marker.
        if self.previous != Some(id) {
            let text = serde_json::to_vec(fields)?;
            self.page.extend(
                u32::try_from(text.len())
                    .map_err(|_| invalid())?
                    .to_le_bytes(),
            );
            self.page.extend(text);
            self.previous = Some(id);
        } else {
            self.page.extend(0u32.to_le_bytes());
        }
        self.page.extend(
            u32::try_from(data.len())
                .map_err(|_| invalid())?
                .to_le_bytes(),
        );
        self.page.extend(data);
        if (self.dir.count as usize).is_multiple_of(PAGE) {
            self.flush_page()?;
        }
        Ok(())
    }
    fn flush_page(&mut self) -> io::Result<()> {
        if self.page.is_empty() {
            return Ok(());
        }
        let mut page = std::mem::take(&mut self.page);
        let b = self.block(&page)?;
        self.pages.push(b);
        self.previous = None;
        page.clear();
        self.page = page;
        Ok(())
    }
    pub fn finish(mut self, path: &Path, source: [u8; 32]) -> io::Result<()> {
        self.flush_page()?;
        self.keys.clear();
        let docs = std::mem::take(&mut self.dir.docs);
        let count = docs.len() as u32;
        for doc in docs {
            let b = self.block(&serde_json::to_vec(&doc)?)?;
            self.pages.push(b);
        }
        let mut bytes = Vec::new();
        bytes.extend(self.dir.count.to_le_bytes());
        bytes.extend(count.to_le_bytes());
        for (gram, list) in std::mem::take(&mut self.dir.grams) {
            let data: Vec<_> = list.into_iter().flat_map(u32::to_le_bytes).collect();
            let Block(pos, len, hash) = self.block(&data)?;
            bytes.extend(gram.to_le_bytes());
            bytes.extend(pos.to_le_bytes());
            bytes.extend(len.to_le_bytes());
            bytes.extend(hash);
        }
        for Block(pos, len, hash) in &self.pages {
            self.file.write_all(&pos.to_le_bytes())?;
            self.file.write_all(&len.to_le_bytes())?;
            self.file.write_all(hash)?;
            self.end += 24;
        }

        let Block(pos, len, hash) = self.block(&bytes)?;
        self.file.seek(SeekFrom::Start(0))?;
        self.file.write_all(MAGIC)?;
        self.file.write_all(&source)?;
        self.file.write_all(&pos.to_le_bytes())?;
        self.file.write_all(&len.to_le_bytes())?;
        self.file.write_all(&hash)?;
        self.file.flush()?;
        self.file.get_ref().as_file().sync_all()?;
        self.file.into_inner()?.persist(path)?;
        Ok(())
    }
}

pub struct Index {
    file: Mutex<File>,
    end: u64,
    count: usize,
    documents: usize,
    grams: Vec<(u32, Block)>,
}
impl Index {
    pub fn open(path: &Path, source: [u8; 32]) -> io::Result<Self> {
        let mut file = File::open(path)?;
        let mut h = [0; HEADER as usize];
        file.read_exact(&mut h)?;
        if &h[..8] != MAGIC || h[8..40] != source {
            return Err(invalid());
        }
        let end = u64::from_le_bytes(h[40..48].try_into().unwrap());
        let block = Block(
            end,
            u64::from_le_bytes(h[48..56].try_into().unwrap()),
            h[56..].try_into().unwrap(),
        );
        let size = file.metadata()?.len();
        let bytes = block.read(&mut file, size)?;
        if end.checked_add(block.1) != Some(size) || bytes.len() < 8 || (bytes.len() - 8) % 28 != 0
        {
            return Err(invalid());
        }
        let count = u32::from_le_bytes(bytes[..4].try_into().unwrap()) as usize;
        let documents = u32::from_le_bytes(bytes[4..8].try_into().unwrap()) as usize;
        if documents > count {
            return Err(invalid());
        }
        let table = end
            .checked_sub(24 * (count.div_ceil(PAGE) as u64 + documents as u64))
            .filter(|&t| t >= HEADER)
            .ok_or_else(invalid)?;
        let grams = bytes[8..]
            .as_chunks::<28>()
            .0
            .iter()
            .map(|p| {
                (
                    u32::from_le_bytes(p[..4].try_into().unwrap()),
                    header(&p[4..]),
                )
            })
            .collect();
        Ok(Self {
            file: Mutex::new(file),
            end: table,
            count,
            documents,
            grams,
        })
    }
    pub fn len(&self) -> usize {
        self.count
    }
    pub fn read(&self, b: Block) -> io::Result<Vec<u8>> {
        let mut f = self.file.lock().map_err(|_| invalid())?;
        b.read(&mut f, self.end)
    }
    fn at(&self, number: usize) -> io::Result<Vec<u8>> {
        let mut f = self.file.lock().map_err(|_| invalid())?;
        f.seek(SeekFrom::Start(self.end + number as u64 * 24))?;
        let mut raw = [0; 24];
        f.read_exact(&mut raw)?;
        header(&raw).read(&mut f, self.end)
    }
    pub fn page(
        &self,
        number: usize,
        mut visit: impl FnMut(&Text, &[u8]) -> io::Result<()>,
    ) -> io::Result<()> {
        if number >= self.len().div_ceil(PAGE) {
            return Err(invalid());
        }
        let buf = self.at(number)?;
        let mut data = buf.as_slice();
        let mut key = None;
        for _ in 0..PAGE.min(self.len() - number * PAGE) {
            let text = field(&mut data)?;
            if !text.is_empty() {
                key = Some(serde_json::from_slice(text)?);
            }
            visit(key.as_ref().ok_or_else(invalid)?, field(&mut data)?)?;
        }
        if !data.is_empty() {
            return Err(invalid());
        }
        Ok(())
    }
    // When the UI needs every match, very broad queries are cheaper against
    // the already resident names than thousands of random reads on its thread.
    pub fn for_filter(&self, needle: &str) -> Option<Vec<usize>> {
        let min = grams(needle)
            .filter_map(|gram| {
                let i = self
                    .grams
                    .binary_search_by_key(&gram, |entry| entry.0)
                    .ok()?;
                let (_, Block(_, bytes, _)) = self.grams[i];
                Some(bytes / 4)
            })
            .min();
        if min.is_some_and(|count| count > 128) {
            return None;
        }
        self.search(needle, self.len()).ok()
    }
    pub fn search(&self, needle: &str, limit: usize) -> io::Result<Vec<usize>> {
        let needle = needle.to_lowercase();
        self.search_by(&needle, limit, |fields| {
            fields.iter().any(|v| v.to_lowercase().contains(&needle))
        })
    }
    pub fn search_by(
        &self,
        needle: &str,
        limit: usize,
        accept: impl Fn(&Text) -> bool,
    ) -> io::Result<Vec<usize>> {
        let mut rare: Option<Block> = None;
        for gram in grams(needle) {
            let Ok(i) = self.grams.binary_search_by_key(&gram, |entry| entry.0) else {
                return Ok(vec![]);
            };
            let b = self.grams[i].1;
            if rare.is_none_or(|old| b.1 < old.1) {
                rare = Some(b);
            }
        }
        let mut hits = vec![];
        // Document IDs increase by first appearance. Once the first runs alone
        // fill the page, every remaining document starts after its last hit.
        let mut guaranteed = 0usize;
        let mut consider = |id: usize| -> io::Result<bool> {
            if id >= self.documents {
                return Err(invalid());
            }
            let raw = self.at(self.len().div_ceil(PAGE) + id)?;
            let doc: Document = serde_json::from_slice(&raw)?;
            if accept(&doc.text) {
                for (i, (start, end)) in doc.runs.into_iter().enumerate() {
                    if start >= end || end as usize > self.count {
                        return Err(invalid());
                    }
                    if i == 0 {
                        guaranteed += (end - start) as usize;
                    }
                    hits.push((start, end));
                }
            }
            Ok(guaranteed >= limit)
        };
        if let Some(b) = rare {
            let ids = self.read(b)?;
            if ids.len() % 4 != 0 || ids.len() / 4 > self.documents {
                return Err(invalid());
            }
            for raw in ids.as_chunks::<4>().0 {
                if consider(u32::from_le_bytes(*raw) as usize)? {
                    break;
                }
            }
        } else {
            for id in 0..self.documents {
                if consider(id)? {
                    break;
                }
            }
        }
        hits.sort_unstable();
        Ok(hits
            .into_iter()
            .flat_map(|(a, b)| a as usize..b as usize)
            .take(limit)
            .collect())
    }
}
fn header(bytes: &[u8]) -> Block {
    Block(
        u64::from_le_bytes(bytes[..8].try_into().unwrap()),
        u64::from_le_bytes(bytes[8..16].try_into().unwrap()),
        bytes[16..24].try_into().unwrap(),
    )
}
fn field<'a>(input: &mut &'a [u8]) -> io::Result<&'a [u8]> {
    let mut raw = [0; 4];
    input.read_exact(&mut raw)?;
    let (value, next) = input
        .split_at_checked(u32::from_le_bytes(raw) as usize)
        .ok_or_else(invalid)?;
    *input = next;
    Ok(value)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn disjoint_runs_preserve_position_and_cross_page_boundaries() {
        let temp = tempfile::tempdir().unwrap();
        let db = temp.path().join("test.rdc");
        let mut out = Writer::new(temp.path()).unwrap();
        for n in 0..300u32 {
            let text = match n % 3 {
                0 => "midnight",
                1 => "night",
                _ => "sun",
            };
            out.push(
                &[text.into(), "".into(), "".into(), "".into()],
                &n.to_le_bytes(),
            )
            .unwrap();
        }
        out.finish(&db, [7; 32]).unwrap();
        let i = Index::open(&db, [7; 32]).unwrap();
        assert_eq!(i.search("Night", 4).unwrap(), vec![0, 1, 3, 4]);
        assert_eq!(i.search("night", 300).unwrap().len(), 200);
        let mut values = vec![];
        i.page(2, |_, b| {
            values.push(u32::from_le_bytes(b.try_into().unwrap()));
            Ok(())
        })
        .unwrap();
        assert_eq!(values, (256..300).collect::<Vec<_>>());
        assert!(i.page(3, |_, _| Ok(())).is_err());
        drop(i);
        let mut raw = std::fs::read(&db).unwrap();
        raw[HEADER as usize] ^= 1;
        std::fs::write(&db, raw).unwrap();
        let i = Index::open(&db, [7; 32]).unwrap();
        assert!(i.page(0, |_, _| Ok(())).is_err());
        assert!(i.page(1, |_, _| Ok(())).is_ok());
    }
}
