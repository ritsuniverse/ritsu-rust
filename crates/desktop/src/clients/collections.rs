//! Read another client's collections without changing its files.
#![cfg_attr(not(test), allow(dead_code))]

use crate::collections::{Brought, Folder};
use ritsu_contracts::{picked::Picked, presets};
use serde::Deserialize;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

pub(crate) struct Library {
    /// Lazer-like roots the library reads.
    pub roots: Vec<PathBuf>,
    /// Other files and their keys.
    pub files: Vec<(PathBuf, String)>,
}

pub(crate) enum From {
    Lazer {
        root: PathBuf,
        /// ritsu/library.json when present.
        extra: Option<PathBuf>,
    },
    Stable {
        file: PathBuf,
    },
}

pub(crate) struct Read {
    pub collections: Vec<Brought>,
    /// Distinct difficulties in the library.
    pub maps: usize,
    pub missing: usize,
}

pub(crate) fn read(from: &From, library: &Library) -> Result<Read, String> {
    read_with(from, library, &|root| {
        crate::lazer::read_helper(root, Some("--collections"))
    })
}

fn read_with(
    from: &From,
    library: &Library,
    helper: &dyn Fn(&Path) -> Result<Vec<u8>, String>,
) -> Result<Read, String> {
    let mut source = HashMap::new();
    let mut collections = match from {
        From::Stable { file } => stable(&fs::read(file).map_err(|e| e.to_string())?)?,
        From::Lazer { root, extra } => {
            let mut rows = Vec::new();
            lazer(&helper(root)?, &mut source, |id, item| {
                rows.push((id, item))
            })?;
            if let Some(data) = extra.as_ref().and_then(|path| fs::read(path).ok()) {
                let data = data.strip_prefix(&[0xef, 0xbb, 0xbf]).unwrap_or(&data);
                if let Ok(extra) = serde_json::from_slice::<Extra>(data) {
                    extra.apply(&mut rows);
                }
            }
            rows.into_iter().map(|(_, item)| item).collect()
        }
    };

    // Until lookup finishes, the file sets contain lower-case MD5s.
    let mut wanted = HashSet::new();
    for item in &collections {
        wanted.extend(item.files.iter().cloned());
        for folder in &item.folders {
            wanted.extend(folder.files.iter().cloned());
        }
    }
    let mut keys = HashMap::new();
    let mut seen = HashSet::new();
    for root in &library.roots {
        if wanted.is_empty() {
            break;
        }
        if !seen.insert(root) {
            continue;
        }
        let mut linked = HashMap::new();
        let files = if matches!(from, From::Lazer {root: path,..} if path == root) {
            &source
        } else {
            lazer(&helper(root)?, &mut linked, |_, _| {})?;
            &linked
        };
        wanted.retain(|hash| {
            if let Some(key) = files.get(hash) {
                keys.insert(hash.clone(), key.clone());
                false
            } else {
                true
            }
        });
    }
    for (path, key) in &library.files {
        if wanted.is_empty() {
            break;
        }
        if let Ok(bytes) = fs::read(path) {
            let hash = format!("{:x}", md5::compute(bytes));
            if wanted.remove(&hash) {
                keys.insert(hash, key.clone());
            }
        }
    }
    let maps = keys.len();
    let missing = wanted.len();
    for hash in wanted {
        if let Some(key) = source.remove(&hash) {
            keys.insert(hash, key);
        }
    }

    let resolve = |hash: String| keys.get(&hash).cloned();
    for item in &mut collections {
        item.files = std::mem::take(&mut item.files)
            .into_iter()
            .filter_map(resolve)
            .collect();
        for folder in &mut item.folders {
            folder.files = std::mem::take(&mut folder.files)
                .into_iter()
                .filter_map(resolve)
                .collect();
        }
        item.mods = std::mem::take(&mut item.mods)
            .into_iter()
            .filter_map(|(hash, mods)| Some((resolve(hash)?, mods)))
            .collect();
    }
    Ok(Read {
        collections,
        maps,
        missing,
    })
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Line {
    Collection {
        id: String,
        name: String,
        hashes: Vec<String>,
    },
    File {
        md5: String,
        file: String,
    },
}

fn lazer(
    data: &[u8],
    files: &mut HashMap<String, String>,
    mut add: impl FnMut(String, Brought),
) -> Result<(), String> {
    for line in serde_json::Deserializer::from_slice(data).into_iter::<Line>() {
        match line.map_err(|e| e.to_string())? {
            Line::Collection { id, name, hashes } => add(
                id,
                Brought {
                    name,
                    files: hashes
                        .into_iter()
                        .filter(|h| !h.is_empty())
                        .map(|h| h.to_ascii_lowercase())
                        .collect(),
                    ..Default::default()
                },
            ),
            Line::File { md5, file } => {
                files.insert(md5.to_ascii_lowercase(), format!("lazer:{file}"));
            }
        }
    }
    Ok(())
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "PascalCase")]
struct Extra {
    subgroups: Vec<Group>,
    exclusive_folders: HashSet<String>,
    collection_mods: Vec<Choice>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Group {
    id: String,
    collection_id: String,
    name: String,
    hashes: Vec<String>,
    parent_id: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Choice {
    collection_id: String,
    hash: String,
    ruleset: String,
    mods: String,
}

impl Extra {
    fn apply(self, rows: &mut [(String, Brought)]) {
        let mut items = HashMap::new();
        for (id, item) in rows {
            item.single = self.exclusive_folders.contains(id);
            items.insert(id.as_str(), item);
        }
        let mut indices = HashMap::new();
        for group in &self.subgroups {
            if let Some(item) = items.get_mut(group.collection_id.as_str()) {
                indices.insert(
                    (group.collection_id.as_str(), group.id.as_str()),
                    item.folders.len(),
                );
                item.folders.push(Folder {
                    name: group.name.clone(),
                    files: group
                        .hashes
                        .iter()
                        .filter(|h| !h.is_empty())
                        .map(|h| h.to_ascii_lowercase())
                        .collect(),
                    single: self.exclusive_folders.contains(&group.id),
                    parent: None,
                });
            }
        }
        for group in &self.subgroups {
            let id = group.collection_id.as_str();
            if let Some(item) = items.get_mut(id) {
                let index = indices[&(id, group.id.as_str())];
                item.folders[index].parent = group
                    .parent_id
                    .as_deref()
                    .and_then(|p| indices.get(&(id, p)).copied());
            }
        }
        for choice in self.collection_mods {
            if choice.ruleset != "osu" {
                continue;
            }
            let Some(item) = items.get_mut(choice.collection_id.as_str()) else {
                continue;
            };
            let hash = choice.hash.to_ascii_lowercase();
            if !item.files.contains(&hash) && !item.folders.iter().any(|f| f.files.contains(&hash))
            {
                continue;
            }
            let data = serde_json::json!([{"Name":"Collection","RulesetShortName":"osu","ModsJson":choice.mods}]);
            if let Ok((mut presets, _)) = presets::import_json(data.to_string().as_bytes(), &[]) {
                if let Some(preset) = presets.pop() {
                    item.mods.insert(hash, Picked::Standard(preset.config));
                }
            }
        }
    }
}

struct Db<'a>(&'a [u8]);

impl<'a> Db<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], String> {
        let (bytes, rest) = self
            .0
            .split_at_checked(n)
            .ok_or("Truncated collection.db")?;
        self.0 = rest;
        Ok(bytes)
    }

    fn count(&mut self, minimum: usize) -> Result<usize, String> {
        let n = i32::from_le_bytes(self.take(4)?.try_into().unwrap());
        if n < 0 || n as usize > self.0.len() / minimum {
            return Err("Invalid collection.db count".into());
        }
        Ok(n as usize)
    }

    fn string(&mut self) -> Result<&'a str, String> {
        match self.take(1)?[0] {
            0 => return Ok(""),
            11 => (),
            _ => return Err("Invalid collection.db string".into()),
        }
        let mut size = 0usize;
        for shift in (0..=28).step_by(7) {
            let byte = self.take(1)?[0];
            if shift == 28 && byte > 7 {
                break;
            }
            size |= usize::from(byte & 127) << shift;
            if byte < 128 {
                return std::str::from_utf8(self.take(size)?).map_err(|e| e.to_string());
            }
        }
        Err("Invalid collection.db string length".into())
    }
}

fn stable(bytes: &[u8]) -> Result<Vec<Brought>, String> {
    let mut db = Db(bytes);
    db.take(4)?; // Version.
    let mut rows = Vec::new();
    for _ in 0..db.count(5)? {
        let mut item = Brought {
            name: db.string()?.into(),
            ..Default::default()
        };
        for _ in 0..db.count(1)? {
            let hash = db.string()?;
            if !hash.is_empty() {
                item.files.insert(hash.to_ascii_lowercase());
            }
        }
        rows.push(item);
    }
    Ok(rows)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{cell::RefCell, fs};

    #[test]
    fn stable_strings_counts_and_truncation() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("collection.db");
        let from = From::Stable { file: file.clone() };
        let library = Library {
            roots: vec![],
            files: vec![],
        };
        let parse = |bytes: &[u8]| {
            fs::write(&file, bytes).unwrap();
            read(&from, &library)
        };
        let mut bytes = vec![1, 0, 0, 0, 2, 0, 0, 0, 0, 0, 0, 0, 0, 11, 128, 1];
        bytes.extend("é".repeat(64).as_bytes());
        bytes.extend([1, 0, 0, 0, 11, 32]);
        bytes.extend([b'a'; 32]);
        let result = parse(&bytes).unwrap();
        assert_eq!(result.collections.len(), 2);
        assert!(result.collections[0].name.is_empty());
        assert_eq!(result.collections[1].name, "é".repeat(64));
        assert_eq!(result.missing, 1);
        for end in [0, 4, 8, 14, 15, 144, 149, 181] {
            assert!(parse(&bytes[..end]).is_err());
        }
        for pos in [4, 144] {
            for n in [i32::MAX, -1] {
                let mut bad = bytes.clone();
                bad[pos..pos + 4].copy_from_slice(&n.to_le_bytes());
                assert!(parse(&bad).is_err());
            }
        }
        bytes[14..19].fill(255);
        assert!(parse(&bytes).is_err());
    }

    #[test]
    fn roots_before_files_before_unlinked_store() {
        let dir = tempfile::tempdir().unwrap();
        let local = dir.path().join("local");
        fs::write(&local, b"local").unwrap();
        let other = dir.path().join("other");
        fs::write(&other, b"other").unwrap();
        let a = format!("{:x}", md5::compute(b"local"));
        let b = format!("{:x}", md5::compute(b"other"));
        let c = "c".repeat(32);
        let d = "d".repeat(32);
        let source = format!(
            r#"{{"id":"1","name":"A","hashes":["{a}","{b}","{c}","{d}","{d}"]}}
{{"md5":"{b}","file":"{0}"}}
{{"md5":"{c}","file":"{0}"}}"#,
            "0".repeat(64)
        );
        let calls = RefCell::new(vec![]);
        let helper = |path: &Path| {
            calls.borrow_mut().push(path.to_owned());
            Ok(if path == Path::new("source") {
                source.clone()
            } else {
                format!(
                    r#"{{"md5":"{}","file":"{}"}}"#,
                    a.to_uppercase(),
                    "1".repeat(64)
                )
            }
            .into_bytes())
        };
        let from = From::Lazer {
            root: "source".into(),
            extra: None,
        };
        let mut library = Library {
            roots: vec!["linked".into(), "linked".into()],
            files: vec![(local, "wrong".into()), (other, "right".into())],
        };
        let result = read_with(&from, &library, &helper).unwrap();
        assert_eq!((result.maps, result.missing), (2, 2));
        assert_eq!(
            result.collections[0].files,
            [
                "right".into(),
                format!("lazer:{}", "1".repeat(64)),
                format!("lazer:{}", "0".repeat(64))
            ]
            .into()
        );
        assert_eq!(calls.borrow().len(), 2);
        calls.borrow_mut().clear();
        library.roots.push("source".into());
        let result = read_with(&from, &library, &helper).unwrap();
        assert_eq!((result.maps, result.missing), (3, 1));
        assert_eq!(calls.borrow().len(), 2);
    }

    #[test]
    fn ritsu_folders_and_mods() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("library.json");
        let data = r#"{"Subgroups":[{"Id":"x","CollectionId":"a","ParentId":"y","Name":"Nested","Hashes":["abc"]},{"Id":"y","CollectionId":"a","Name":"Base","Hashes":[]}],
        "ExclusiveFolders":["x","a"],"Other":true,"CollectionMods":[
        {"CollectionId":"a","Hash":"ABC","Ruleset":"osu","Mods":"[{\"acronym\":\"HD\"}]"},
        {"CollectionId":"a","Hash":"def","Ruleset":"taiko","Mods":"[{\"acronym\":\"HD\"}]"},
        {"CollectionId":"a","Hash":"ghi","Ruleset":"osu","Mods":"[{\"acronym\":\"XYZ\"}]"}]}"#;
        fs::write(&file, format!("\u{feff}{data}")).unwrap();
        let from = From::Lazer {
            root: "source".into(),
            extra: Some(file.clone()),
        };
        let library = Library {
            roots: vec![],
            files: vec![],
        };
        let helper = |_: &Path| {
            Ok(br#"{"id":"a","name":"A","hashes":["ABC","def","ghi"]}
{"md5":"abc","file":"one"}
{"md5":"def","file":"two"}
{"md5":"ghi","file":"three"}"#
                .to_vec())
        };
        let result = read_with(&from, &library, &helper).unwrap();
        let item = &result.collections[0];
        assert!(item.single && item.folders[0].single && !item.folders[1].single);
        assert_eq!(item.folders[0].parent, Some(1));
        assert!(item.folders[0].files.contains("lazer:one"));
        assert_eq!(item.mods.len(), 1);
        assert!(item.mods.contains_key("lazer:one"));
        fs::write(file, b"{").unwrap();
        let result = read_with(&from, &library, &helper).unwrap();
        assert_eq!(result.collections[0].files.len(), 3);
        assert!(result.collections[0].folders.is_empty());
    }
}
