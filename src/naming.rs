//! Shared naming helpers for locally stored solution files.

/// Returns the filename stem used for generated solution files.
pub(crate) fn solution_stem(question_id: &str, slug: &str) -> String {
    format!("{:0>4}_{}", question_id, slug.replace('-', "_"))
}

/// Converts a solution filename stem back to a LeetCode slug.
///
/// The numeric prefix is optional so legacy slug-only filenames remain usable.
pub(crate) fn slug_from_solution_stem(stem: &str) -> String {
    let stem = stem
        .split_once('_')
        .filter(|(prefix, _)| prefix.len() >= 4 && prefix.bytes().all(|byte| byte.is_ascii_digit()))
        .map(|(_, slug)| slug)
        .unwrap_or(stem);
    stem.replace('_', "-")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn solution_stem_pads_ids_to_four_digits() {
        assert_eq!(solution_stem("1", "two-sum"), "0001_two_sum");
        assert_eq!(solution_stem("4152", "some-problem"), "4152_some_problem");
        assert_eq!(
            solution_stem("10000", "future-problem"),
            "10000_future_problem"
        );
    }

    #[test]
    fn slug_from_solution_stem_supports_prefixed_and_legacy_names() {
        assert_eq!(slug_from_solution_stem("0001_two_sum"), "two-sum");
        assert_eq!(slug_from_solution_stem("4152_some_problem"), "some-problem");
        assert_eq!(slug_from_solution_stem("two_sum"), "two-sum");
    }
}
