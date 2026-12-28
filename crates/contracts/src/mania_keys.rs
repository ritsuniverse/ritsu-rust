//! Per-profile Windows virtual keys in left-to-right column order.
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const MAX_COLUMNS: usize = 18;

#[derive(Clone, Debug, PartialEq, Default, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ManiaKeys(BTreeMap<u8, Vec<u16>>);

// ppy's SingleStageVariantGenerator and DualStageVariantGenerator (MIT).
// Odd counts above 10 have no equal-stage variant. Give the extra key to stage 2.
const DEFAULTS: [&[u16]; MAX_COLUMNS] = [
    &[32],
    &[70, 74],
    &[70, 32, 74],
    &[68, 70, 74, 75],
    &[68, 70, 32, 74, 75],
    &[83, 68, 70, 74, 75, 76],
    &[83, 68, 70, 32, 74, 75, 76],
    &[65, 83, 68, 70, 74, 75, 76, 186],
    &[65, 83, 68, 70, 32, 74, 75, 76, 186],
    &[65, 83, 68, 70, 86, 78, 74, 75, 76, 186],
    &[69, 82, 86, 73, 79, 68, 70, 71, 74, 75, 76],
    &[87, 69, 82, 73, 79, 80, 68, 70, 71, 74, 75, 76],
    &[87, 69, 82, 73, 79, 80, 68, 70, 71, 66, 74, 75, 76],
    &[87, 69, 82, 86, 73, 79, 80, 68, 70, 71, 66, 74, 75, 76],
    &[87, 69, 82, 86, 73, 79, 80, 83, 68, 70, 71, 74, 75, 76, 186],
    &[
        81, 87, 69, 82, 73, 79, 80, 219, 83, 68, 70, 71, 74, 75, 76, 186,
    ],
    &[
        81, 87, 69, 82, 73, 79, 80, 219, 83, 68, 70, 71, 66, 74, 75, 76, 186,
    ],
    &[
        81, 87, 69, 82, 86, 73, 79, 80, 219, 83, 68, 70, 71, 66, 74, 75, 76, 186,
    ],
];

impl ManiaKeys {
    pub fn valid(keys: &[u16]) -> bool {
        (1..=MAX_COLUMNS).contains(&keys.len())
            && keys
                .iter()
                .enumerate()
                .all(|(i, k)| matches!(*k,8..=26 | 28..=254 | 0x10d) && !keys[..i].contains(k))
    }

    pub fn keys(&self, count: u8) -> &[u16] {
        let n = count as usize;
        if !(1..=MAX_COLUMNS).contains(&n) {
            return &[];
        }
        self.0
            .get(&count)
            .filter(|keys| keys.len() == n && Self::valid(keys))
            .map_or(DEFAULTS[n - 1], Vec::as_slice)
    }

    /// The whole layout at once, so that two keys can change places.
    pub fn set(&mut self, keys: Vec<u16>) -> bool {
        let valid = Self::valid(&keys);
        if valid {
            self.0.insert(keys.len() as u8, keys);
        }
        valid
    }

    pub fn bind(&mut self, count: u8, column: usize, code: u16) -> bool {
        let mut keys = self.keys(count).to_vec();
        let Some(key) = keys.get_mut(column) else {
            return false;
        };
        *key = code;
        if !Self::valid(&keys) {
            return false;
        }
        self.0.insert(count, keys);
        true
    }

    pub fn reset(&mut self, count: u8) {
        self.0.remove(&count);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn layouts_are_distinct_and_changes_are_local() {
        let mut keys = ManiaKeys::default();
        for n in 1..=18 {
            assert_eq!(keys.keys(n).len(), n as usize);
            assert!(ManiaKeys::valid(keys.keys(n)));
        }
        assert_eq!(keys.keys(4), [68, 70, 74, 75]);
        assert!(!keys.bind(4, 0, 27));
        assert!(!keys.bind(4, 0, 74));
        assert!(keys.bind(4, 0, 269));
        let mut keys: ManiaKeys =
            serde_json::from_slice(&serde_json::to_vec(&keys).unwrap()).unwrap();
        assert_eq!(keys.keys(4), [269, 70, 74, 75]);
        assert_eq!(keys.keys(5), [68, 70, 32, 74, 75]);
        keys.reset(4);
        assert_eq!(keys.keys(4), [68, 70, 74, 75]);
        let bad: ManiaKeys = serde_json::from_str(r#"{"4":[68,68,74,75]}"#).unwrap();
        assert_eq!(bad.keys(4), keys.keys(4));
    }
}
