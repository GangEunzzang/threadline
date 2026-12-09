use crate::ids::FeatureId;

/// Keeps the first occurrence of each pinned feature that still exists, in the order given.
pub fn clean(ids: &[FeatureId], known: &[FeatureId]) -> Vec<FeatureId> {
    let mut out: Vec<FeatureId> = Vec::new();
    for id in ids {
        if known.contains(id) && !out.contains(id) {
            out.push(id.clone());
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(n: u32) -> FeatureId {
        FeatureId::from_number(n)
    }

    #[test]
    fn keeps_order_drops_duplicates_and_unknown() {
        let known = [id(1), id(2), id(3)];
        assert_eq!(clean(&[id(3), id(9), id(1), id(3)], &known), vec![id(3), id(1)]);
        assert!(clean(&[], &known).is_empty());
    }
}
