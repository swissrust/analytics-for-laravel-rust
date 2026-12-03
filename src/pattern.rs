//! Patterns for paths: `*` stands for one segment, `**` for any number of them.

/// Whether a path fits a pattern. `/blog/*` fits `/blog/hello`, `/docs/**` fits everything
/// under `/docs`, and a pattern without stars fits only itself.
pub fn matches(pattern: &str, path: &str) -> bool {
    let segments = |text: &str| -> Vec<String> {
        text.split('/')
            .filter(|segment| !segment.is_empty())
            .map(str::to_owned)
            .collect()
    };

    fits(&segments(pattern), &segments(path))
}

fn fits(pattern: &[String], path: &[String]) -> bool {
    match pattern.split_first() {
        None => path.is_empty(),
        Some((first, rest)) if first == "**" => {
            (0..=path.len()).any(|skipped| fits(rest, &path[skipped..]))
        }
        Some((first, rest)) => match path.split_first() {
            Some((segment, remaining)) => segment_fits(first, segment) && fits(rest, remaining),
            None => false,
        },
    }
}

/// A segment's pattern may hold stars of its own: `post-*` fits `post-7`.
fn segment_fits(pattern: &str, segment: &str) -> bool {
    match pattern.split_once('*') {
        None => pattern == segment,
        Some((before, after)) => {
            segment.len() >= before.len() + after.len().min(segment.len())
                && segment.starts_with(before)
                && (after.is_empty() || {
                    let rest = &segment[before.len()..];
                    (0..=rest.len())
                        .filter(|start| rest.is_char_boundary(*start))
                        .any(|start| segment_fits(after, &rest[start..]))
                })
        }
    }
}

/// Whether a path fits any pattern of a list separated by commas.
pub(crate) fn matches_any(patterns: &str, path: &str) -> bool {
    patterns
        .split(',')
        .map(str::trim)
        .filter(|pattern| !pattern.is_empty())
        .any(|pattern| matches(pattern, path))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stars_stand_for_segments() {
        assert!(matches("/pricing", "/pricing"));
        assert!(matches("/pricing", "/pricing/"));
        assert!(!matches("/pricing", "/pricing/team"));
        assert!(matches("/blog/*", "/blog/hello"));
        assert!(!matches("/blog/*", "/blog"));
        assert!(!matches("/blog/*", "/blog/2026/hello"));
        assert!(matches("/docs/**", "/docs"));
        assert!(matches("/docs/**", "/docs/a/b/c"));
        assert!(matches("/**/edit", "/posts/7/edit"));
        assert!(matches("/posts/post-*", "/posts/post-7"));
        assert!(matches("/*", "/anything"));
        assert!(matches("/", "/"));
        assert!(!matches("/", "/x"));
        assert!(matches("/files/*.pdf", "/files/prices.pdf"));
        assert!(!matches("/files/*.pdf", "/files/prices.png"));
    }

    #[test]
    fn a_list_fits_when_one_of_it_does() {
        assert!(matches_any("/admin/**, /up", "/admin/users"));
        assert!(matches_any("/admin/**, /up", "/up"));
        assert!(!matches_any("/admin/**, /up", "/"));
        assert!(!matches_any("", "/"));
    }
}
