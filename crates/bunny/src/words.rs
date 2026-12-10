//! Small helpers for plain-English counts: "1 package", "2 packages".

/// `n` and the noun, singular for 1: `count(1, "package", "packages")` is
/// "1 package".
pub fn count(n: usize, one: &str, many: &str) -> String {
    if n == 1 {
        format!("1 {one}")
    } else {
        format!("{n} {many}")
    }
}

/// "was" for 1, "were" otherwise.
pub fn was(n: usize) -> &'static str {
    if n == 1 {
        "was"
    } else {
        "were"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_is_singular() {
        assert_eq!(count(1, "package", "packages"), "1 package");
        assert_eq!(count(0, "package", "packages"), "0 packages");
        assert_eq!(count(3, "line", "lines"), "3 lines");
        assert_eq!(was(1), "was");
        assert_eq!(was(2), "were");
    }
}
