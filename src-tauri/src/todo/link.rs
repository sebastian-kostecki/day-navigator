//! The read half of adding a GitLab issue by link: parse the pasted string,
//! read the issue with one read-only `glab api` call and refuse a closed one.
//! No `tauri` and no store: the caller runs it outside any store lock, then
//! writes the entry with `add_gitlab_linked`.
//!
//! Every failure maps to a value-free `TodoError`; nothing here logs.

use super::TodoError;
use crate::cli::{CliRunner, GitlabConfig};
use crate::gitlab::fetch::fetch_issue_by_path;
use crate::gitlab::link::{LinkRejected, parse_issue_link};
use crate::gitlab::{self, GitlabError, GitlabItem, IssueState};

/// An open issue read by link, with the account it was read under.
#[derive(Debug, Clone)]
pub struct LinkRead {
    pub item: GitlabItem,
    /// `gitlab::account_key` of the config the issue was read with.
    pub account: String,
}

impl From<LinkRejected> for TodoError {
    fn from(e: LinkRejected) -> Self {
        match e {
            LinkRejected::Malformed => TodoError::InvalidLink,
            LinkRejected::WrongHost => TodoError::WrongHost,
            LinkRejected::MergeRequest => TodoError::MergeRequestLink,
            LinkRejected::NotAnIssue => TodoError::NotAnIssueLink,
        }
    }
}

fn from_read_error(e: GitlabError) -> TodoError {
    match e {
        GitlabError::Unavailable => TodoError::GitlabUnavailable,
        GitlabError::LoggedOut => TodoError::GitlabLoggedOut,
        GitlabError::ToolMissing => TodoError::GlabMissing,
        // A 404 or 403, another failed read, an unreadable answer: the issue
        // cannot be had.
        _ => TodoError::IssueNotFound,
    }
}

/// Parses `url` for the configured host, reads the issue and refuses a closed
/// one. `config` is `None` when no usable `gitlab` block exists.
pub fn read_link(
    runner: &CliRunner,
    config: Option<&GitlabConfig>,
    url: &str,
) -> Result<LinkRead, TodoError> {
    let config = config.ok_or(TodoError::GitlabNotConfigured)?;
    let (path, iid) = parse_issue_link(url, &config.host)?;
    let (item, state) =
        fetch_issue_by_path(runner, &config.host, &path, &iid).map_err(from_read_error)?;
    if state == IssueState::Closed {
        return Err(TodoError::IssueClosed);
    }
    Ok(LinkRead {
        item,
        account: gitlab::account_key(config),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn read_errors_keep_their_own_message() {
        assert!(matches!(
            from_read_error(GitlabError::ToolMissing),
            TodoError::GlabMissing
        ));
        assert!(matches!(
            from_read_error(GitlabError::Unavailable),
            TodoError::GitlabUnavailable
        ));
        assert!(matches!(
            from_read_error(GitlabError::Failed { exit_code: Some(1) }),
            TodoError::IssueNotFound
        ));
    }
}
