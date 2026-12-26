//! `Dir[]`-style patterns matched against paths, without a filesystem.

/// `pattern` with each `{a,b}` written out, outermost first.
pub(super) fn expand_braces(pattern: &str) -> Vec<String> {
    let Some(open) = pattern.find('{') else { return vec![pattern.to_string()] };
    let mut depth = 0usize;
    let mut cuts = vec![open];
    let mut close = None;
    for (at, c) in pattern.char_indices().skip_while(|(at, _)| *at < open) {
        match c {
            '{' => depth += 1,
            ',' if depth == 1 => cuts.push(at),
            '}' => {
                depth -= 1;
                if depth == 0 {
                    close = Some(at);
                    break;
                }
            }
            _ => {}
        }
    }
    let Some(close) = close else { return vec![pattern.to_string()] };
    cuts.push(close);
    cuts.windows(2)
        .flat_map(|cut| expand_braces(&format!("{}{}{}", &pattern[..open], &pattern[cut[0] + 1..cut[1]], &pattern[close + 1..])))
        .collect()
}

/// Does `pattern` name `path` or a directory it is under? Both relative to
/// the same root, with `/` between names.
pub(super) fn covers(pattern: &str, path: &str) -> bool {
    covers_from(pattern, path, 1)
}

/// Does `pattern` name `path` itself?
pub(super) fn names(pattern: &str, path: &str) -> bool {
    covers_from(pattern, path, path.split('/').filter(|s| !s.is_empty()).count())
}

/// [`covers`], by a path of `shortest` names or more.
pub(super) fn covers_from(pattern: &str, path: &str, shortest: usize) -> bool {
    let path: Vec<&str> = path.split('/').filter(|s| !s.is_empty()).collect();
    let unlinked = vec![false; path.len()];
    expand_braces(pattern).iter().any(|pattern| {
        let pattern: Vec<&str> = pattern.split('/').filter(|s| !s.is_empty() && *s != ".").collect();
        !pattern.is_empty() && (shortest.max(1)..=path.len()).any(|end| segments_match(&pattern, &path[..end], &unlinked[..end]))
    })
}

/// `**` spans any number of directories; `*` matches within one name. Not a name starting with `.` unless the
/// pattern's own piece does, as `Dir[]` leaves dotfiles and dot-directories out of `*` and `**`.
pub(super) fn segments_match(pattern: &[&str], path: &[&str], linked: &[bool]) -> bool {
    let hidden = |name: &&str| name.starts_with('.');
    match (pattern.first(), path.first()) {
        (None, None) => true,
        (Some(&"**"), _) => {
            segments_match(&pattern[1..], path, linked)
                || (path.first().is_some_and(|n| !hidden(n))
                    && !linked.first().copied().unwrap_or(false)
                    && segments_match(pattern, &path[1..], &linked[1..]))
        }
        (Some(p), Some(name)) => {
            (!hidden(name) || p.starts_with('.'))
                && name_match(&p.chars().collect::<Vec<_>>(), &name.chars().collect::<Vec<_>>())
                && segments_match(&pattern[1..], &path[1..], &linked[1..])
        }
        _ => false,
    }
}

fn name_match(pattern: &[char], name: &[char]) -> bool {
    match pattern.first() {
        None => name.is_empty(),
        Some('*') => (0..=name.len()).any(|i| name_match(&pattern[1..], &name[i..])),
        Some('?') => !name.is_empty() && name_match(&pattern[1..], &name[1..]),
        Some('[') if pattern[1..].contains(&']') => {
            let end = 1 + pattern[1..].iter().position(|c| *c == ']').expect("guarded");
            let (negated, set) = match &pattern[1..end] {
                ['!' | '^', rest @ ..] => (true, rest),
                set => (false, set),
            };
            let Some(first) = name.first() else { return false };
            let mut within = false;
            let mut at = 0;
            while at < set.len() {
                if at + 2 < set.len() && set[at + 1] == '-' {
                    within |= (set[at]..=set[at + 2]).contains(first);
                    at += 3;
                } else {
                    within |= set[at] == *first;
                    at += 1;
                }
            }
            within != negated && name_match(&pattern[end + 1..], &name[1..])
        }
        Some(c) => name.first() == Some(c) && name_match(&pattern[1..], &name[1..]),
    }
}

#[cfg(test)]
mod tests {
    use super::{covers, expand_braces};

    #[test]
    fn a_pattern_covers_what_it_names_and_what_is_under_it() {
        for (pattern, path, covered) in [
            ("lib/rubocop/**", "lib/rubocop/cop/a.rb", true),
            ("lib/rubocop/**", "lib/rubocop.rb", false),
            ("lib/rubocop", "lib/rubocop/cop/a.rb", true),
            ("lib/rubocop/", "lib/rubocop_ext/a.rb", false),
            ("lib/*.rb", "lib/a.rb", true),
            ("lib/*.rb", "lib/sub/a.rb", false),
            ("**/*_dev.rb", "app/models/x_dev.rb", true),
            ("**/*_dev.rb", "x_dev.rb", true),
            ("{lib/rubocop,db/seeds}/**", "db/seeds/a.rb", true),
            ("lib/{a,{b,c}}.rb", "lib/c.rb", true),
            ("lib/?.rb", "lib/ab.rb", false),
            ("lib/[a-c].rb", "lib/b.rb", true),
            ("lib/[!a-c].rb", "lib/b.rb", false),
            ("./lib/a.rb", "lib/a.rb", true),
            ("lib/?.rb", "lib/é.rb", true),
            ("lib/[é].rb", "lib/é.rb", true),
        ] {
            assert_eq!(covers(pattern, path), covered, "{pattern} on {path}");
        }
        assert_eq!(expand_braces("a{b,c}d{e,f}"), ["abde", "abdf", "acde", "acdf"]);
    }
}
