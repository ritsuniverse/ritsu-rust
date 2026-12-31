//! Window state belongs to the interactive library, never to a worker's
//! immutable one-row selection. Disk identities survive any reordering.
use super::*;
use ritsu_client::Browse;
use std::collections::{BTreeSet, HashSet};

type KeyOrder = [String; 4];
fn key(m: &MapInfo, sort: usize) -> KeyOrder {
    let title = m.title.to_lowercase();
    let artist = m.artist.to_lowercase();
    let mapper = m.creator.to_lowercase();
    [
        [&title, &artist, &mapper][sort].clone(),
        title,
        artist,
        mapper,
    ]
}
impl Browser {
    fn column(&self, p: usize) -> io::Result<Vec<(u64, usize, usize)>> {
        let mut out = Vec::new();
        self.locator.page(p, |_, b| {
            if b.len() % 16 != 0 {
                return Err(invalid());
            }
            for w in b.as_chunks::<16>().0 {
                let id = u64::from_le_bytes(w[..8].try_into().unwrap());
                let row = u32::from_le_bytes(w[8..12].try_into().unwrap()) as usize;
                let set = u32::from_le_bytes(w[12..].try_into().unwrap()) as usize;
                if row >= self.source.len() || set >= self.len() {
                    return Err(invalid());
                }
                out.push((id, row, set));
            }
            Ok(())
        })?;
        Ok(out)
    }
    fn find(&self, hash: &str) -> io::Result<Option<usize>> {
        let needle = fingerprint(hash);
        let mut lo = 0;
        let mut hi = self.source.len().div_ceil(1024);
        while lo < hi {
            let p = (lo + hi) / 2;
            let nums = self.column(p)?;
            if nums.last().ok_or_else(invalid)?.0 < needle {
                lo = p + 1;
                continue;
            }
            if nums[0].0 > needle {
                hi = p;
                continue;
            }
            for &(_, row, _) in nums.iter().filter(|v| v.0 == needle) {
                let mut found = false;
                let mut j = 0;
                self.source.page(row / 128, |_, b| {
                    if j == row % 128 {
                        found = serde_json::from_slice::<Identity>(b)?
                            .map
                            .eq_ignore_ascii_case(hash)
                    }
                    j += 1;
                    Ok(())
                })?;
                if found {
                    return Ok(Some(row));
                }
            }
            return Ok(None);
        }
        Ok(None)
    }
    fn owners(&self, rows: &[usize]) -> io::Result<Vec<usize>> {
        let mut last = usize::MAX;
        let mut nums = Vec::new();
        let mut result = Vec::with_capacity(rows.len());
        for &row in rows {
            if row / 1024 != last {
                last = row / 1024;
                nums = self.column(last)?
            }
            result.push(nums.get(row % 1024).ok_or_else(invalid)?.2);
        }
        Ok(result)
    }
    fn ranks(&self, sets: &[usize], sort: usize) -> io::Result<Vec<usize>> {
        if sort == 0 {
            return Ok(sets.to_vec());
        }
        let mut res = Vec::with_capacity(sets.len());
        let mut cache = BTreeMap::new();
        let mut last = usize::MAX;
        for &id in sets {
            if id / 128 != last {
                cache = self.records(&[id])?;
                last = id / 128;
            }
            res.push(cache.get(&id).ok_or_else(invalid)?[1 + sort] as usize);
        }
        Ok(res)
    }
    fn ids(&self, ranks: &[usize], sort: usize) -> io::Result<Vec<usize>> {
        if sort == 0 {
            return Ok(ranks.to_vec());
        }
        let data = self.records(ranks)?;
        Ok(ranks
            .iter()
            .map(|rank| data[rank][sort - 1] as usize)
            .collect())
    }
    fn insertion(
        &self,
        sorted: &[usize],
        filtered: bool,
        sort: usize,
        needle: &KeyOrder,
    ) -> io::Result<usize> {
        let mut lo = 0;
        let mut hi = if filtered { sorted.len() } else { self.len() };
        while lo < hi {
            let mid = (lo + hi) / 2;
            let rank = if filtered { sorted[mid] } else { mid };
            let id = self.ids(&[rank], sort)?[0];
            let row = self.records(&[id])?[&id][4] as usize;
            let mut left = false;
            let mut j = 0;
            self.source.page(row / 128, |f, _| {
                if j == row % 128 {
                    left = &[
                        f[sort].to_lowercase(),
                        f[0].to_lowercase(),
                        f[1].to_lowercase(),
                        f[2].to_lowercase(),
                    ] <= needle;
                }
                j += 1;
                Ok(())
            })?;
            if left {
                lo = mid + 1
            } else {
                hi = mid
            }
        }
        Ok(lo)
    }
}
/// Sets read on each side of the middle of a page.
const AROUND: usize = 32;
/// As far as the selection moves without another page, with six sets to spare.
const NEAR: usize = AROUND - 6;
pub(crate) struct Pager {
    browser: Browser,
    files: PathBuf,
    label: Arc<str>,
    // Source ordinal + title set. None is a profile download.
    rows: Vec<Option<(usize, usize)>>,
    tail: usize,
    last: Option<Browse>,
    center: usize,
    selected: usize,
    filtered: Vec<usize>,
    local: Vec<(usize, Vec<usize>)>,
    total: usize,
    count: usize,
    pub(crate) generation: u32,
    pub(crate) jump: Option<usize>,
    pub(crate) reuse: bool,
}
impl Pager {
    pub(crate) fn open_library(
        dir: &Path,
        files: &Path,
        label: Arc<str>,
        source: rdc::Index,
        path: &Path,
        digest: [u8; 32],
    ) -> io::Result<Library> {
        let b = Browser::connect(dir, path, Arc::new(source), digest, false, &|_| {})?;
        Self::start(b, dir, files, label)
    }
    pub(crate) fn start(
        browser: Browser,
        dir: &Path,
        files: &Path,
        label: Arc<str>,
    ) -> io::Result<Library> {
        let mut lib = Library::new(dir.to_owned());
        let mut this = Self {
            browser,
            files: files.to_owned(),
            label,
            rows: vec![],
            tail: 0,
            last: None,
            center: 0,
            selected: 0,
            filtered: vec![],
            local: vec![],
            total: 0,
            count: 0,
            generation: 0,
            jump: None,
            reuse: true,
        };
        let mut pins = BTreeSet::new();
        for name in ["collections.json", "playlists.json", "favorites.json"] {
            if let Ok(bytes) = std::fs::read(dir.join(name)) {
                if let Ok(v) = serde_json::from_slice::<serde_json::Value>(&bytes) {
                    collect_hashes(&v, &mut pins)
                }
            }
        }
        let mut rows: Vec<usize> = (0..128.min(this.browser.source.len())).collect();
        for h in pins {
            if let Some(row) = this.browser.find(&h)? {
                rows.push(row)
            }
        }
        this.extend(&mut lib, rows)?;
        this.tail = lib.maps.len();
        lib.pager = Some(Box::new(this));
        Ok(lib)
    }
    fn extend(&mut self, lib: &mut Library, mut rows: Vec<usize>) -> io::Result<()> {
        let have: HashSet<_> = self.rows.iter().flatten().map(|v| v.0).collect();
        rows.sort_unstable();
        rows.dedup();
        rows.retain(|i| !have.contains(i));
        let owners = self.browser.owners(&rows)?;
        let mut blocks = lib
            .linked
            .as_ref()
            .and_then(|s| s.pages.as_ref())
            .map(|p| p.blocks[..p.blocks.len().min(lib.maps.len())].to_vec())
            .unwrap_or_default();
        if let Some(first) = blocks.first().copied() {
            blocks.resize(lib.maps.len(), first)
        }
        let mut cursor = 0;
        while let Some(&next) = rows.get(cursor) {
            let page = next / rdc::PAGE;
            let mut j = page * rdc::PAGE;
            self.browser.source.page(page, |fields, data| {
                if rows.get(cursor) == Some(&j) {
                    append(lib, &mut blocks, &self.files, &self.label, fields, data)?;
                    self.rows.push(Some((j, owners[cursor])));
                    cursor += 1;
                }
                j += 1;
                Ok(())
            })?;
        }
        attach(lib, &self.files, self.browser.source.clone(), blocks);
        Ok(())
    }
    pub(crate) fn total(&self) -> usize {
        self.browser.source.len() + self.rows.iter().filter(|r| r.is_none()).count()
    }
    pub(crate) fn invalidate(&mut self) {
        self.last = None;
    }
    pub(crate) fn pin(&mut self) {
        self.tail = self.rows.len();
    }
    fn plan(&mut self, lib: &Library, req: &Browse) -> io::Result<()> {
        self.filtered.clear();
        self.local.clear();
        self.count = self.browser.source.len();
        let (needle, matches) = req.text_predicate();
        if !req.text.is_empty() {
            let hits = self
                .browser
                .source
                .search_by(&needle, self.count, |f| matches(f, ""))?;
            self.count = hits.len();
            let mut sets = self.browser.owners(&hits)?;
            sets.sort_unstable();
            sets.dedup();
            self.filtered = self.browser.ranks(&sets, req.sort)?;
            self.filtered.sort_unstable();
        }
        let mut local = BTreeMap::new();
        for (i, slot) in self.rows.iter().enumerate() {
            if slot.is_some() {
                continue;
            }
            let m = &lib.maps[i];
            if !req.text.is_empty()
                && !matches(
                    &[
                        m.title.clone(),
                        m.artist.clone(),
                        m.creator.clone(),
                        m.version.clone(),
                    ],
                    &m.catalogue.tags,
                )
            {
                continue;
            }
            self.count += 1;
            local
                .entry((key(m, req.sort), m.catalogue.set_id.clone()))
                .or_insert_with(Vec::new)
                .push(i);
        }
        for ((key, _), members) in local {
            let pos =
                self.browser
                    .insertion(&self.filtered, !req.text.is_empty(), req.sort, &key)?;
            self.local.push((pos + self.local.len(), members));
        }
        self.total = if req.text.is_empty() {
            self.browser.len()
        } else {
            self.filtered.len()
        } + self.local.len();
        Ok(())
    }
    fn position(&self, set: usize, req: &Browse) -> io::Result<Option<usize>> {
        let mut rank = self.browser.ranks(&[set], req.sort)?[0];
        if !req.text.is_empty() {
            let Ok(i) = self.filtered.binary_search(&rank) else {
                return Ok(None);
            };
            rank = i;
        }
        for (p, _) in &self.local {
            if *p <= rank {
                rank += 1
            } else {
                break;
            }
        }
        Ok(Some(rank))
    }
    fn select_rank(&self, i: usize, req: &Browse) -> io::Result<Option<usize>> {
        if let Some(Some((_, s))) = self.rows.get(i) {
            self.position(*s, req)
        } else {
            Ok(self.local.iter().find(|(_, v)| v.contains(&i)).map(|v| v.0))
        }
    }
    fn update(
        &mut self,
        lib: &mut Library,
        selected: &mut usize,
        ui: &mut ritsu_client::Client,
    ) -> io::Result<()> {
        let imported = lib.maps.len() != self.rows.len();
        if imported {
            self.rows.resize(lib.maps.len(), None);
            self.pin();
        }
        if *selected >= self.tail {
            self.pin()
        }
        let req = ui.browse_request();
        if req.manual {
            self.last = None;
            ui.set_live_page(None);
            return Ok(());
        }
        if req.complete {
            let missing = (0..self.browser.source.len()).collect();
            self.extend(lib, missing)?;
            self.pin();
            self.last = None;
            self.generation = self.generation.wrapping_add(1);
            ui.set_live_page(None);
            return Ok(());
        }
        let changed = imported || self.last.as_ref() != Some(&req);
        let moved = *selected != self.selected;
        let jump = self.jump.take().or_else(|| ui.take_page_jump());
        let offset = ui.page_offset();
        if !changed && !moved && jump.is_none() && offset.abs_diff(self.center) < 12 {
            return Ok(());
        }
        if changed {
            self.plan(lib, &req)?;
        }
        let focus = self.select_rank(*selected, &req)?;
        // Its neighbours are there too: the page and what comes from it stay.
        if !changed && jump.is_none() && focus.is_some_and(|f| f.abs_diff(self.center) <= NEAR) {
            self.selected = *selected;
            if offset.abs_diff(self.center) < 12 {
                return Ok(());
            }
        }
        let moved = *selected != self.selected;
        let center = jump
            .or_else(|| {
                if changed || moved {
                    Some(focus.unwrap_or(0))
                } else {
                    None
                }
            })
            .unwrap_or(offset)
            .min(self.total.saturating_sub(1));
        if !changed && !moved && jump.is_none() && center.abs_diff(self.center) < 12 {
            return Ok(());
        }
        let mut positions: BTreeSet<_> =
            (center.saturating_sub(AROUND)..(center + AROUND + 1).min(self.total)).collect();
        if let Some(f) = focus {
            positions.extend(f.saturating_sub(6)..(f + 7).min(self.total));
        }
        let mut disk = vec![];
        let mut logical = vec![];
        for pos in positions {
            let skip = self.local.partition_point(|(p, _)| *p < pos);
            if self.local.get(skip).is_some_and(|(p, _)| *p == pos) {
                continue;
            }
            let rank = pos - skip;
            disk.push(if req.text.is_empty() {
                rank
            } else {
                self.filtered[rank]
            });
            logical.push(pos);
        }
        let ids = self.browser.ids(&disk, req.sort)?;
        let sets = self.browser.records(&ids)?;
        let mut requested = Vec::new();
        for id in &ids {
            requested.extend(sets[id][4..].iter().map(|&r| r as usize));
        }
        let mapping: HashMap<_, _> = ids.into_iter().zip(logical).collect();
        // Evict only unpinned rows which have actually left the window.
        // Swap in reverse so a moved row cannot be evicted a second time.
        if *selected < self.tail {
            let mut blocks = lib
                .linked
                .as_ref()
                .and_then(|s| s.pages.as_ref())
                .ok_or_else(invalid)?
                .blocks
                .clone();
            if let Some(first) = blocks.first().copied() {
                blocks.resize(self.rows.len(), first)
            }
            for i in (self.tail..self.rows.len()).rev() {
                if !self.reuse || self.rows[i].is_some_and(|(_, set)| !mapping.contains_key(&set)) {
                    self.rows.swap_remove(i);
                    lib.maps.swap_remove(i);
                    lib.files.swap_remove(i);
                    lib.ids.swap_remove(i);
                    lib.covers.swap_remove(i);
                    blocks.swap_remove(i);
                }
            }
            attach(lib, &self.files, self.browser.source.clone(), blocks);
        }
        self.extend(lib, requested)?;
        let mut ranks: Vec<_> = self
            .rows
            .iter()
            .map(|slot| {
                slot.and_then(|(_, s)| mapping.get(&s).copied())
                    .unwrap_or(usize::MAX)
            })
            .collect();
        for (rank, rows) in &self.local {
            for &i in rows {
                ranks[i] = *rank
            }
        }
        if jump.is_some() {
            if let Some(i) = ranks.iter().position(|&v| v == center) {
                *selected = i;
                self.pin()
            }
        }
        self.center = center;
        self.selected = *selected;
        self.last = Some(req);
        self.generation = self.generation.wrapping_add(1);
        ui.set_live_page(Some(ritsu_client::LivePage {
            ranks,
            source: self
                .rows
                .iter()
                .enumerate()
                .map(|(i, slot)| slot.map_or(i, |t| t.0))
                .collect(),
            sets: self.total,
            rows: self.count,
            scroll: !changed && !moved && jump.is_none(),
        }));
        Ok(())
    }
}
fn collect_hashes(v: &serde_json::Value, pins: &mut BTreeSet<String>) {
    match v {
        serde_json::Value::String(s) => {
            let hash = s
                .strip_prefix("lazer:")
                .unwrap_or_else(|| s.rsplit(['/', '\\']).next().unwrap_or(""));
            if valid_hash(hash) {
                pins.insert(hash.to_ascii_lowercase());
            }
        }
        serde_json::Value::Array(a) => {
            for item in a {
                collect_hashes(item, pins)
            }
        }
        serde_json::Value::Object(o) => {
            for item in o.values() {
                collect_hashes(item, pins)
            }
        }
        _ => {}
    }
}
/// The files of a library that is read by pages.
pub(crate) struct Names(Arc<rdc::Index>);
impl Names {
    pub(crate) fn collect(&self, names: &mut HashSet<String>) -> Result<(), String> {
        for page in 0..self.0.len().div_ceil(rdc::PAGE) {
            let read = self.0.page(page, |_, row| {
                let row = serde_json::from_slice::<Identity>(row)?;
                names.insert(row.map.to_ascii_lowercase());
                Ok(())
            });
            read.map_err(|e| e.to_string())?;
        }
        Ok(())
    }
}

impl Library {
    pub(crate) fn names(&self) -> Option<Names> {
        let pager = self.pager.as_ref()?;
        Some(Names(pager.browser.source.clone()))
    }
    /// Stops reading it by pages.
    pub(crate) fn read_all(&mut self) -> io::Result<()> {
        let Some(mut pager) = self.pager.take() else {
            return Ok(());
        };
        let rows = (0..pager.browser.source.len()).collect();
        pager.extend(self, rows)
    }
    /// Rehydrate persisted or in-session references before rebuilding row maps.
    pub(crate) fn pin_linked<'a>(
        &mut self,
        hashes: impl IntoIterator<Item = &'a str>,
    ) -> io::Result<()> {
        let Some(mut pager) = self.pager.take() else {
            return Ok(());
        };
        let result = (|| {
            let mut rows = Vec::new();
            for hash in hashes {
                if valid_hash(hash) {
                    if let Some(i) = pager.browser.find(hash)? {
                        rows.push(i)
                    }
                }
            }
            if !rows.is_empty() {
                pager.extend(self, rows)?;
                pager.pin();
                pager.invalidate();
            }
            Ok(())
        })();
        self.pager = Some(pager);
        result
    }
    pub(crate) fn page_revision(&self, revision: u64) -> u64 {
        revision.wrapping_add((self.pager.as_ref().map_or(0, |p| p.generation) as u64) << 32)
    }
    pub(crate) fn page_update(
        &mut self,
        selected: &mut usize,
        ui: &mut ritsu_client::Client,
    ) -> io::Result<()> {
        let Some(mut pager) = self.pager.take() else {
            ui.set_live_page(None);
            return Ok(());
        };
        let result = pager.update(self, selected, ui);
        if pager.last.is_some()
            || pager.rows.iter().flatten().count() != pager.browser.source.len()
            || result.is_err()
        {
            self.pager = Some(pager)
        }
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture(dir: &Path) -> io::Result<Library> {
        let mut data = Vec::new();
        for i in 0..4400usize {
            let row = serde_json::json!({"map":format!("{i:064x}"),"audio":format!("{i:064x}"),
       "setId":format!("s{}",i/2),"hits":[null,null,null,null],"title":format!("Track {:04}",i/2),
       "creator":format!("m{}",i/2%3),"artist":format!("a{}",i/2%7),
       "version":i.to_string(),"duration_ms":90000,"count":20});
            data.extend(format!("{row}\n").bytes());
        }
        let files = dir.join("files");
        super::super::super::load(dir, &files, &data, 0, "Test".into(), false)
            .map_err(io::Error::other)
    }
    #[test]
    fn a_click_on_a_map_that_is_there_leaves_the_list_alone() -> io::Result<()> {
        let temp = tempfile::tempdir()?;
        let mut lib = fixture(temp.path())?;
        let mut selected = 0;
        let mut client = ritsu_client::Client::default();
        client.reveal_map();
        lib.page_update(&mut selected, &mut client)?;
        let row = |lib: &Library, title: &str| {
            let found = lib.maps.iter().position(|m| m.title == title);
            found.unwrap_or_else(|| panic!("{title}"))
        };
        let (before, files) = (lib.page_revision(1), lib.files.clone());
        for title in ["Track 0003", "Track 0020", "Track 0011"] {
            selected = row(&lib, title);
            lib.page_update(&mut selected, &mut client)?;
            assert_eq!(lib.maps[selected].title, title);
            assert_eq!(lib.page_revision(1), before, "{title}");
            assert_eq!(lib.files, files);
        }
        // Near the edge, the next ones are read.
        selected = row(&lib, "Track 0030");
        lib.page_update(&mut selected, &mut client)?;
        assert_ne!(lib.page_revision(1), before);
        assert_eq!(lib.maps[selected].title, "Track 0030");
        row(&lib, "Track 0050");
        Ok(())
    }
    #[test]
    fn reference_lookup_reopens_collection_and_local_import_stays_searchable() -> io::Result<()> {
        let temp = tempfile::tempdir()?;
        let dir = temp.path();
        let mut lib = fixture(dir)?;
        let mut selected = 0;
        let mut client = ritsu_client::Client::default();
        let mut collections = crate::collections::Store::default();
        client.reveal_map();
        lib.page_update(&mut selected, &mut client)?;
        assert_eq!(lib.pager.as_ref().unwrap().total(), 4400);
        lib.pager.as_mut().unwrap().jump = Some(2199);
        lib.page_update(&mut selected, &mut client)?;
        let expected = lib.files[selected].clone();
        assert_eq!(
            expected.file_name().unwrap().to_str().unwrap(),
            format!("{:064x}", 4398)
        );
        let revision = lib.page_revision(1);
        collections.sync(&lib, revision);
        use ritsu_contracts::collections::Edit;
        let id = collections
            .edit(&lib, revision, Edit::Create(None, "Practice".into()))
            .unwrap()
            .unwrap();
        collections
            .edit(&lib, revision, Edit::Put(id, vec![selected]))
            .unwrap();
        drop(lib);
        let mut lib = fixture(dir)?;
        let restored = collections.sync(&lib, revision + 1).unwrap();
        let saved = *restored.rows[0].maps.iter().next().unwrap();
        assert_eq!(lib.files[saved], expected);
        assert_eq!(
            lib.linked_for(saved).unwrap().asset(saved).unwrap().audio,
            expected
        );
        assert!(lib.maps.len() < 200);
        let mut extra = Library::new(dir.into());
        let mut m = lib.maps[0].clone();
        m.title = "Local addition".into();
        m.catalogue = Default::default();
        extra.maps.push(m);
        extra.ids.push("local-song".into());
        extra.files.push(dir.join("new.osu"));
        extra.covers.push(None);
        let local = lib.maps.len();
        assert!(crate::catalogue::append(&mut lib, extra));
        selected = 0;
        lib.page_update(&mut selected, &mut client)?;
        assert_eq!(lib.pager.as_ref().unwrap().total(), 4401);
        assert_eq!(
            crate::queue::key(&lib, local).as_deref(),
            Some("local:local-song")
        );
        for (query, expected_count) in [
            ("addition", 1),
            // The unqualified term also matches version 2199.
            ("Track 2199", 3),
            ("title=2199", 2),
            // 315 two-row sets and the newly imported local difficulty.
            ("artist=a0", 631),
            ("notfound", 0),
        ] {
            client.benchmark_filter(query, None);
            lib.page_update(&mut selected, &mut client)?;
            assert_eq!(lib.pager.as_ref().unwrap().count, expected_count, "{query}");
        }
        assert_eq!(lib.files[saved], expected);
        assert!(lib.linked_for(local).is_none());
        assert_eq!(
            lib.linked_for(saved).unwrap().asset(saved).unwrap().audio,
            expected
        );
        Ok(())
    }
}
