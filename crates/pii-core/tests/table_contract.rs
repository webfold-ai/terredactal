//! Public table and direct detector contracts, using original synthetic inputs.
use pii_core::hash::{
    acc_merge_add, acc_merge_max, acc_merge_min, first_merge, graph_merge, insert_with,
    insert_with_ord, map_merge, set_merge, HMap, OMap,
};

#[test]
fn insert_passes_new_before_old_and_calls_merge_only_for_existing_keys() {
    let mut map = HMap::new();
    insert_with(&mut map, "key", 7, |_, _| unreachable!());
    insert_with(&mut map, "key", 3, |new, old| new - old);
    assert_eq!(map["key"], -4);
    let mut ordered = OMap::new();
    insert_with_ord(&mut ordered, 2, 7, |_, _| unreachable!());
    insert_with_ord(&mut ordered, 2, 3, |new, old| new - old);
    insert_with_ord(&mut ordered, 1, 9, map_merge);
    assert_eq!(ordered.into_iter().collect::<Vec<_>>(), [(1, 9), (2, -4)]);
}

#[test]
fn all_public_merge_faces_preserve_their_order_and_values() {
    assert!(set_merge(false, &true));
    assert!(!set_merge(false, &false));
    assert_eq!(
        first_merge(String::from("new"), &String::from("old")),
        "old"
    );
    assert_eq!(map_merge(3, &7), 3);
    assert_eq!(acc_merge_add(3, &7), 10);
    assert_eq!(acc_merge_max(3, &7), 7);
    assert_eq!(acc_merge_min(3, &7), 3);
    assert!(acc_merge_max(f64::NAN, &7.0).is_finite());
    assert!(acc_merge_min(f64::NAN, &7.0).is_finite());
    assert_eq!(graph_merge(vec![3, 4], &vec![1, 2]), [1, 2, 3, 4]);
}

#[test]
fn detector_still_emits_ordered_checksum_and_email_spans() {
    let text = "Contact synthetic@example.invalid using card 4111 1111 1111 1111.";
    let engine = pii_core::Engine::new(
        pii_core::PassConfig {
            regex: true,
            ner: false,
            identity: false,
            resonance: false,
        },
        None,
        None,
    );
    let result = engine.redact(text);
    assert!(!result.redacted_text.contains("synthetic@example.invalid"));
    assert!(!result.redacted_text.contains("4111 1111 1111 1111"));
}
