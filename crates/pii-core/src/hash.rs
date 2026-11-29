//! Table updates implemented with the Rust standard collections.
//!
//! The public merge callback receives `(new, old)`. A missing key is inserted without
//! invoking that callback. These helpers keep the existing detector API; they do not
//! implement or vendor Apeiron tables, hashing algorithms or an external proof port.
#![allow(clippy::implicit_hasher, clippy::ptr_arg)]

use std::collections::{BTreeMap, HashMap};
use std::hash::Hash;

pub type HMap<K, V> = HashMap<K, V>;
pub type OMap<K, V> = BTreeMap<K, V>;

/// Insert a missing key, or merge a replacement while retaining the old value on panic.
pub fn insert_with<K: Eq + Hash, V>(
    table: &mut HMap<K, V>,
    key: K,
    incoming: V,
    merge: impl FnOnce(V, &V) -> V,
) {
    if let Some(current) = table.get_mut(&key) {
        let replacement = merge(incoming, current);
        *current = replacement;
    } else {
        table.insert(key, incoming);
    }
}

/// The same update contract on a table whose iteration order follows its keys.
pub fn insert_with_ord<K: Ord, V>(
    table: &mut OMap<K, V>,
    key: K,
    incoming: V,
    merge: impl FnOnce(V, &V) -> V,
) {
    if let Some(current) = table.get_mut(&key) {
        let replacement = merge(incoming, current);
        *current = replacement;
    } else {
        table.insert(key, incoming);
    }
}

/// Boolean union.
pub fn set_merge(incoming: bool, current: &bool) -> bool {
    *current || incoming
}
/// Keep the first value associated with a key.
pub fn first_merge<T: Clone>(_: T, current: &T) -> T {
    current.clone()
}
/// Replace an existing value.
pub fn map_merge<T>(incoming: T, _: &T) -> T {
    incoming
}
/// Add the incoming value to the current value, in that order.
pub fn acc_merge_add<T: Copy + std::ops::Add<Output = T>>(incoming: T, current: &T) -> T {
    *current + incoming
}
/// Keep the current value unless the incoming value compares greater.
pub fn acc_merge_max<T: Copy + PartialOrd>(incoming: T, current: &T) -> T {
    if incoming > *current {
        return incoming;
    }
    *current
}
/// Keep the current value unless the incoming value compares smaller.
pub fn acc_merge_min<T: Copy + PartialOrd>(incoming: T, current: &T) -> T {
    if incoming < *current {
        return incoming;
    }
    *current
}
/// Append incoming links after existing links. The borrowed Vec signature is retained.
pub fn graph_merge<T: Clone>(incoming: Vec<T>, current: &Vec<T>) -> Vec<T> {
    current.iter().cloned().chain(incoming).collect()
}
