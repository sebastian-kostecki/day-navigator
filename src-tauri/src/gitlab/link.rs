//! Pure parser of a pasted GitLab issue link. No processes, no `tauri`.
//!
//! The result is a validated project path and issue number for the configured
//! host, or a reason the link is not usable. The reason carries no value, so a
//! pasted URL never reaches a log or an error.

use crate::cli::{GitlabHost, IssueIid, ProjectPath};

/// Why a pasted link cannot be used. No variant carries part of the input.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum LinkRejected {
    /// Not a URL of the expected shape (or a project path or number that is not valid).
    #[error("the link is malformed")]
    Malformed,
    /// Another host, a port, user info, or a scheme other than `https`.
    #[error("the link points to another host")]
    WrongHost,
    /// A `/-/merge_requests/<n>` link.
    #[error("the link points to a merge request")]
    MergeRequest,
    /// Any other GitLab page that is not one issue.
    #[error("the link does not point to an issue")]
    NotAnIssue,
}

const SCHEME: &str = "https://";

/// Turns a pasted string into the project path and issue number it names on
/// `host`. Accepts `https://<host>/<project path>/-/issues/<iid>` and the
/// `/-/work_items/<iid>` form, with one optional trailing `/`, a `?query`
/// and a `#fragment`, which are ignored.
pub fn parse_issue_link(
    input: &str,
    host: &GitlabHost,
) -> Result<(ProjectPath, IssueIid), LinkRejected> {
    let input = input.trim();
    let after_scheme = match strip_prefix_ignore_case(input, SCHEME) {
        Some(rest) => rest,
        // A plain `http://` link is a link to the wrong place, not garbage.
        None if strip_prefix_ignore_case(input, "http://").is_some() => {
            return Err(LinkRejected::WrongHost);
        }
        None => return Err(LinkRejected::Malformed),
    };

    let authority_end = after_scheme
        .find(['/', '?', '#'])
        .unwrap_or(after_scheme.len());
    let (authority, rest) = after_scheme.split_at(authority_end);
    if authority.is_empty() {
        return Err(LinkRejected::Malformed);
    }
    // Case-insensitive equality; a port or user info never equals a bare host.
    if !authority.eq_ignore_ascii_case(host.as_str()) {
        return Err(LinkRejected::WrongHost);
    }

    let rest = rest.split('#').next().unwrap_or("");
    let path = rest.split('?').next().unwrap_or("");
    let path = path.strip_prefix('/').ok_or(LinkRejected::Malformed)?;
    let path = path.strip_suffix('/').unwrap_or(path);

    let mut parts = path.split("/-/");
    let project = parts.next().unwrap_or("");
    let target = parts.next().ok_or(LinkRejected::Malformed)?;
    if parts.next().is_some() {
        return Err(LinkRejected::Malformed);
    }
    let project = ProjectPath::parse(project).map_err(|_| LinkRejected::Malformed)?;

    let (kind, number) = match target.split_once('/') {
        Some((kind, number)) => (kind, Some(number)),
        None => (target, None),
    };
    match (kind, number) {
        ("merge_requests", _) => Err(LinkRejected::MergeRequest),
        ("issues" | "work_items", Some(number)) => {
            let iid = IssueIid::parse(number).map_err(|_| LinkRejected::Malformed)?;
            Ok((project, iid))
        }
        // The list page of issues or work items, or any other GitLab page.
        _ => Err(LinkRejected::NotAnIssue),
    }
}

fn strip_prefix_ignore_case<'a>(text: &'a str, prefix: &str) -> Option<&'a str> {
    let head = text.get(..prefix.len())?;
    head.eq_ignore_ascii_case(prefix)
        .then(|| &text[prefix.len()..])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn host() -> GitlabHost {
        GitlabHost::parse("gitlab.example.test").unwrap()
    }

    fn ok(input: &str) -> (String, u64) {
        let (path, iid) = parse_issue_link(input, &host()).expect(input);
        (path.as_str().to_string(), iid.get())
    }

    fn err(input: &str) -> LinkRejected {
        parse_issue_link(input, &host()).expect_err(input)
    }

    #[test]
    fn a_plain_issue_link_is_parsed() {
        assert_eq!(
            ok("https://gitlab.example.test/acme/widgets/-/issues/12"),
            ("acme/widgets".to_string(), 12)
        );
        assert_eq!(
            ok("https://gitlab.example.test/acme/sub/group/widgets/-/issues/7"),
            ("acme/sub/group/widgets".to_string(), 7)
        );
    }

    #[test]
    fn trailing_slash_query_fragment_and_whitespace_are_ignored() {
        let want = ("acme/widgets".to_string(), 12);
        for input in [
            "https://gitlab.example.test/acme/widgets/-/issues/12/",
            "https://gitlab.example.test/acme/widgets/-/issues/12?foo=bar",
            "https://gitlab.example.test/acme/widgets/-/issues/12/?foo=bar",
            "https://gitlab.example.test/acme/widgets/-/issues/12#note_5",
            "https://gitlab.example.test/acme/widgets/-/issues/12?a=b#note_5",
            "https://gitlab.example.test/acme/widgets/-/issues/12/#note_5",
            "  https://gitlab.example.test/acme/widgets/-/issues/12 \n",
        ] {
            assert_eq!(ok(input), want, "{input:?}");
        }
    }

    #[test]
    fn work_items_links_are_accepted() {
        assert_eq!(
            ok("https://gitlab.example.test/acme/widgets/-/work_items/34"),
            ("acme/widgets".to_string(), 34)
        );
        assert_eq!(
            ok("https://gitlab.example.test/acme/widgets/-/work_items/34/?x=1#y"),
            ("acme/widgets".to_string(), 34)
        );
    }

    #[test]
    fn the_host_is_compared_case_insensitively() {
        assert_eq!(
            ok("https://GitLab.Example.TEST/acme/widgets/-/issues/12"),
            ("acme/widgets".to_string(), 12)
        );
        assert_eq!(
            ok("HTTPS://gitlab.example.test/acme/widgets/-/issues/12"),
            ("acme/widgets".to_string(), 12)
        );
    }

    #[test]
    fn another_host_a_port_user_info_or_http_is_the_wrong_host() {
        for input in [
            "https://other.example.test/acme/widgets/-/issues/12",
            "https://gitlab.example.test.evil.test/acme/widgets/-/issues/12",
            "https://sub.gitlab.example.test/acme/widgets/-/issues/12",
            "https://gitlab.example.test:8443/acme/widgets/-/issues/12",
            "https://user@gitlab.example.test/acme/widgets/-/issues/12",
            "https://user:pw@gitlab.example.test/acme/widgets/-/issues/12",
            "https://gitlab.example.test@other.example.test/acme/widgets/-/issues/12",
            "http://gitlab.example.test/acme/widgets/-/issues/12",
            "http://other.example.test/acme/widgets/-/issues/12",
        ] {
            assert_eq!(err(input), LinkRejected::WrongHost, "{input:?}");
        }
    }

    #[test]
    fn a_merge_request_link_is_told_apart() {
        for input in [
            "https://gitlab.example.test/acme/widgets/-/merge_requests/5",
            "https://gitlab.example.test/acme/widgets/-/merge_requests/5/diffs",
            "https://gitlab.example.test/acme/widgets/-/merge_requests/5/?x=1#y",
        ] {
            assert_eq!(err(input), LinkRejected::MergeRequest, "{input:?}");
        }
    }

    #[test]
    fn other_gitlab_pages_are_not_an_issue() {
        for input in [
            "https://gitlab.example.test/acme/widgets/-/issues",
            "https://gitlab.example.test/acme/widgets/-/issues/",
            "https://gitlab.example.test/acme/widgets/-/work_items",
            "https://gitlab.example.test/acme/widgets/-/pipelines/9",
            "https://gitlab.example.test/acme/widgets/-/tree/main",
            "https://gitlab.example.test/acme/widgets/-/boards",
        ] {
            assert_eq!(err(input), LinkRejected::NotAnIssue, "{input:?}");
        }
    }

    #[test]
    fn malformed_links_are_refused() {
        for input in [
            "",
            "   ",
            "gitlab.example.test/acme/widgets/-/issues/12",
            "ftp://gitlab.example.test/acme/widgets/-/issues/12",
            "https://",
            "https:///acme/widgets/-/issues/12",
            "https://gitlab.example.test",
            "https://gitlab.example.test/",
            "https://gitlab.example.test?x=1",
            "https://gitlab.example.test/acme/widgets",
            "https://gitlab.example.test/acme/widgets/issues/12",
            "https://gitlab.example.test/-/issues/12",
            "https://gitlab.example.test//acme/widgets/-/issues/12",
            "https://gitlab.example.test/acme//widgets/-/issues/12",
            "https://gitlab.example.test/acme/../widgets/-/issues/12",
            "https://gitlab.example.test/-acme/widgets/-/issues/12",
            "https://gitlab.example.test/acme/widgets%2Fx/-/issues/12",
            "https://gitlab.example.test/acme/wid gets/-/issues/12",
            "https://gitlab.example.test/acme/widgets/-/issues/12/extra",
            "https://gitlab.example.test/acme/widgets/-/issues/12//",
            "https://gitlab.example.test/acme/widgets/-/issues/abc",
            "https://gitlab.example.test/acme/widgets/-/issues/12/-/issues/13",
        ] {
            assert_eq!(err(input), LinkRejected::Malformed, "{input:?}");
        }
    }

    #[test]
    fn a_bad_issue_number_is_malformed() {
        for number in [
            "0",
            "012",
            "-1",
            "+1",
            "1.5",
            "99999999999999999999",
            "111111111111111111111",
        ] {
            let input = format!("https://gitlab.example.test/acme/widgets/-/issues/{number}");
            assert_eq!(err(&input), LinkRejected::Malformed, "{number}");
        }
    }

    #[test]
    fn the_path_depth_is_limited_to_twenty_segments() {
        let twenty = vec!["a"; 20].join("/");
        let twenty_one = vec!["a"; 21].join("/");
        assert!(
            parse_issue_link(
                &format!("https://gitlab.example.test/{twenty}/-/issues/1"),
                &host()
            )
            .is_ok()
        );
        assert_eq!(
            err(&format!(
                "https://gitlab.example.test/{twenty_one}/-/issues/1"
            )),
            LinkRejected::Malformed
        );
    }

    #[test]
    fn a_rejection_never_shows_the_input() {
        let input = "https://other.example.test/secret-group/secret-project/-/issues/12";
        let rejected = err(input);
        for text in [
            format!("{rejected:?}"),
            rejected.to_string(),
            format!("{:?}", err("https://gitlab.example.test/secret-group")),
        ] {
            assert!(!text.contains("secret"), "{text}");
            assert!(!text.contains("example"), "{text}");
        }
    }
}
