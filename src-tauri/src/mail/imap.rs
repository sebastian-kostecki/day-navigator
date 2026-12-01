//! The only code that speaks IMAP: implicit TLS with the certificate checked
//! against the Windows store (no switch to skip it), INBOX as the only source,
//! and only moves to an existing folder. Nothing here creates, deletes or
//! renames a folder, and the only expunge is `UID EXPUNGE` of the UIDs just
//! copied.
//!
//! [`ImapSession`] holds the decisions and speaks to a [`Wire`]; [`Connection`]
//! is the wire over the `imap` crate. Server text is never kept: every failure
//! is a [`MailError`] kind.

use std::fmt;
use std::io::{self, Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use ::imap::error::Error as ImapCrateError;
use chrono::{DateTime, Utc};
use imap_proto::{Capability, MailboxDatum, NameAttribute, Response, ResponseCode};
use native_tls::{HandshakeError, TlsConnector};
use serde::Serialize;

use super::MailError;
use super::credentials::Secret;
use super::rules::FetchedMessage;
use super::sender::sender_address;

/// For connecting and for every single read and write.
const TIMEOUT: Duration = Duration::from_secs(30);
/// UIDs per command: each command finishes well within [`TIMEOUT`], and a
/// failure loses track of one such chunk at most.
const UIDS_PER_COMMAND: usize = 100;
const INBOX: &str = "INBOX";
const SELECT_INBOX: &str = "SELECT \"INBOX\"";
const FETCH_QUERY: &str = "(UID FLAGS INTERNALDATE BODY.PEEK[HEADER.FIELDS (FROM)])";
const SEEN: &str = "\\Seen";
const DELETED: &str = "\\Deleted";

/// A folder messages can be moved into. The name is work data.
#[derive(Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Folder {
    /// Readable: decoded from the server's modified UTF-7.
    pub name: String,
    /// The server marks it as its `\Trash`.
    pub is_trash: bool,
}

impl fmt::Debug for Folder {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Folder(trash {}, ..)", self.is_trash)
    }
}

/// A move that did not finish.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stopped {
    /// The messages already moved when it failed.
    pub done: usize,
    pub error: MailError,
}

/// A failure before the first message moved.
impl From<MailError> for Stopped {
    fn from(error: MailError) -> Self {
        Stopped { done: 0, error }
    }
}

/// One logged-in mailbox.
pub trait MailSession {
    fn folders(&mut self) -> Result<Vec<Folder>, MailError>;
    /// Sender and date of every INBOX message not flagged `\Deleted`. Nothing
    /// is marked as read.
    fn fetch_inbox(&mut self) -> Result<Vec<FetchedMessage>, MailError>;
    /// Marks the INBOX messages as read and moves them to `trash_folder`, or to
    /// the server's own Trash when it is `None`.
    fn trash(&mut self, uids: &[u32], trash_folder: Option<&str>) -> Result<(), Stopped>;
    /// Moves the INBOX messages to `folder`.
    fn move_to(&mut self, uids: &[u32], folder: &str) -> Result<(), Stopped>;
    fn logout(self) -> Result<(), MailError>;
}

/// Logs in over implicit TLS on `port`.
pub fn connect(
    host: &str,
    port: u16,
    username: &str,
    secret: &Secret,
) -> Result<impl MailSession + use<>, MailError> {
    // Control characters could end a command and start another.
    if secret.expose().chars().any(char::is_control) {
        return Err(MailError::Auth);
    }
    if username.chars().any(char::is_control) {
        return Err(MailError::InvalidAccount);
    }
    let io_failed = Arc::new(AtomicBool::new(false));
    let socket = Socket {
        tcp: open_tcp(host, port)?,
        failed: Arc::clone(&io_failed),
    };
    let connector = TlsConnector::new().map_err(|_| MailError::Tls)?;
    let stream = connector.connect(host, socket).map_err(|e| match e {
        // A broken or silent line is not a bad certificate.
        HandshakeError::Failure(_) if !io_failed.load(Ordering::SeqCst) => MailError::Tls,
        _ => MailError::Unreachable,
    })?;
    let connection = Connection::login(stream, username, secret)?;
    Ok(ImapSession::new(connection))
}

fn open_tcp(host: &str, port: u16) -> Result<TcpStream, MailError> {
    let addresses = (host, port)
        .to_socket_addrs()
        .map_err(|_| MailError::Unreachable)?;
    for address in addresses {
        if let Ok(tcp) = TcpStream::connect_timeout(&address, TIMEOUT) {
            tcp.set_read_timeout(Some(TIMEOUT))
                .and_then(|()| tcp.set_write_timeout(Some(TIMEOUT)))
                .map_err(|_| MailError::Unreachable)?;
            return Ok(tcp);
        }
    }
    Err(MailError::Unreachable)
}

/// The TCP stream under TLS, noting whether it ever failed.
#[derive(Debug)]
struct Socket {
    tcp: TcpStream,
    failed: Arc<AtomicBool>,
}

impl Socket {
    fn note<T>(&self, result: io::Result<T>) -> io::Result<T> {
        if result.is_err() {
            self.failed.store(true, Ordering::SeqCst);
        }
        result
    }
}

impl Read for Socket {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let result = self.tcp.read(buf);
        self.note(result)
    }
}

impl Write for Socket {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        let result = self.tcp.write(buf);
        self.note(result)
    }

    fn flush(&mut self) -> io::Result<()> {
        let result = self.tcp.flush();
        self.note(result)
    }
}

/// What the server offers for moving.
#[derive(Clone, Copy)]
struct Extensions {
    moves: bool,
    uid_plus: bool,
}

/// A folder as the server names it.
#[derive(Clone)]
struct WireFolder {
    /// Unquoted, still in modified UTF-7.
    name: String,
    is_trash: bool,
}

struct WireMessage {
    uid: u32,
    /// The `From` header block.
    header: Vec<u8>,
    internal_date: DateTime<Utc>,
    /// Flagged `\Deleted`: on its way out already.
    deleted: bool,
}

/// The IMAP commands a session may send, one method each. There is none that
/// creates, deletes or renames a folder, or expunges more than a UID set.
trait Wire {
    fn extensions(&mut self) -> Result<Extensions, MailError>;
    /// The selectable folders.
    fn list(&mut self) -> Result<Vec<WireFolder>, MailError>;
    /// Selects INBOX and returns how many messages it holds.
    fn select_inbox(&mut self) -> Result<u32, MailError>;
    fn fetch_all(&mut self) -> Result<Vec<WireMessage>, MailError>;
    fn add_flag(&mut self, uids: &str, flag: &str) -> Result<(), MailError>;
    fn uid_move(&mut self, uids: &str, folder: &str) -> Result<(), MailError>;
    fn uid_copy(&mut self, uids: &str, folder: &str) -> Result<(), MailError>;
    fn uid_expunge(&mut self, uids: &str) -> Result<(), MailError>;
    fn logout(&mut self) -> Result<(), MailError>;
}

/// Where a move goes.
enum Destination<'a> {
    /// The server's `\Trash`.
    ServerTrash,
    Named(&'a str),
}

struct ImapSession<W: Wire> {
    wire: W,
    /// Listed once per session.
    folders: Option<Vec<WireFolder>>,
    /// The number of INBOX messages, once it is selected.
    inbox: Option<u32>,
}

impl<W: Wire> ImapSession<W> {
    fn new(wire: W) -> Self {
        ImapSession {
            wire,
            folders: None,
            inbox: None,
        }
    }

    fn listed(&mut self) -> Result<&[WireFolder], MailError> {
        if self.folders.is_none() {
            self.folders = Some(self.wire.list()?);
        }
        Ok(self.folders.as_deref().unwrap_or_default())
    }

    fn selected(&mut self) -> Result<u32, MailError> {
        if let Some(count) = self.inbox {
            return Ok(count);
        }
        let count = self.wire.select_inbox()?;
        self.inbox = Some(count);
        Ok(count)
    }

    /// The server's own name of an existing folder other than INBOX. Only such
    /// a name is ever sent, so typed text cannot reach a command.
    fn resolve(&mut self, destination: Destination<'_>) -> Result<String, MailError> {
        let folders = self.listed()?;
        let mut targets = folders
            .iter()
            .filter(|folder| !folder.name.eq_ignore_ascii_case(INBOX));
        let found = match destination {
            Destination::ServerTrash => targets.find(|f| f.is_trash).ok_or(MailError::NoTrash),
            Destination::Named(name) => targets
                .find(|f| readable(&f.name) == name)
                .ok_or(MailError::FolderMissing),
        };
        found.map(|folder| folder.name.clone())
    }

    /// Moves with `UID MOVE`, or else by copying, flagging and expunging exactly
    /// the copied UIDs. Everything is checked before the first message changes.
    fn relocate(
        &mut self,
        uids: &[u32],
        destination: Destination<'_>,
        mark_seen: bool,
    ) -> Result<(), Stopped> {
        if uids.is_empty() {
            return Ok(());
        }
        let folder = self.resolve(destination)?;
        let extensions = self.wire.extensions()?;
        if !extensions.moves && !extensions.uid_plus {
            return Err(MailError::NoMoveSupport.into());
        }
        self.selected()?;
        let mut done = 0;
        for (set, count) in uid_sets(uids) {
            self.relocate_set(&set, &folder, extensions.moves, mark_seen)
                .map_err(|error| Stopped { done, error })?;
            done += count;
        }
        Ok(())
    }

    /// One command's worth of [`ImapSession::relocate`].
    fn relocate_set(
        &mut self,
        set: &str,
        folder: &str,
        moves: bool,
        mark_seen: bool,
    ) -> Result<(), MailError> {
        if mark_seen {
            self.wire.add_flag(set, SEEN)?;
        }
        if moves {
            self.wire.uid_move(set, folder)
        } else {
            // A failed copy stops here, so nothing is flagged or removed.
            self.wire.uid_copy(set, folder)?;
            self.wire.add_flag(set, DELETED)?;
            self.wire.uid_expunge(set)
        }
    }
}

impl<W: Wire> MailSession for ImapSession<W> {
    fn folders(&mut self) -> Result<Vec<Folder>, MailError> {
        Ok(self
            .listed()?
            .iter()
            .map(|folder| Folder {
                name: readable(&folder.name),
                is_trash: folder.is_trash,
            })
            .collect())
    }

    fn fetch_inbox(&mut self) -> Result<Vec<FetchedMessage>, MailError> {
        // `1:*` of an empty mailbox is an error on some servers.
        if self.selected()? == 0 {
            return Ok(Vec::new());
        }
        Ok(self
            .wire
            .fetch_all()?
            .into_iter()
            .filter(|message| !message.deleted)
            .map(|message| FetchedMessage {
                uid: message.uid,
                from: sender_address(&message.header),
                internal_date: message.internal_date,
            })
            .collect())
    }

    fn trash(&mut self, uids: &[u32], trash_folder: Option<&str>) -> Result<(), Stopped> {
        let destination = trash_folder.map_or(Destination::ServerTrash, Destination::Named);
        self.relocate(uids, destination, true)
    }

    fn move_to(&mut self, uids: &[u32], folder: &str) -> Result<(), Stopped> {
        self.relocate(uids, Destination::Named(folder), false)
    }

    fn logout(mut self) -> Result<(), MailError> {
        self.wire.logout()
    }
}

/// `uids` as IMAP sequence sets such as `1:3,7`, a limited number per set, each
/// with how many messages it names.
fn uid_sets(uids: &[u32]) -> Vec<(String, usize)> {
    let mut sorted = uids.to_vec();
    sorted.sort_unstable();
    sorted.dedup();
    sorted
        .chunks(UIDS_PER_COMMAND)
        .map(|chunk| {
            let mut ranges: Vec<(u32, u32)> = Vec::new();
            for &uid in chunk {
                match ranges.last_mut() {
                    Some((_, end)) if end.checked_add(1) == Some(uid) => *end = uid,
                    _ => ranges.push((uid, uid)),
                }
            }
            let set = ranges
                .iter()
                .map(|&(start, end)| {
                    if start == end {
                        start.to_string()
                    } else {
                        format!("{start}:{end}")
                    }
                })
                .collect::<Vec<_>>()
                .join(",");
            (set, chunk.len())
        })
        .collect()
}

/// The message count in the untagged answers to SELECT. An untagged `NO` or
/// `BAD` is a warning (RFC 3501, for example `* NO [ALERT]`) and is skipped like
/// everything but `EXISTS`; the `imap` crate's own `select` panics on one. A
/// tagged refusal never gets here.
fn exists(mut lines: &[u8]) -> Result<u32, MailError> {
    let mut count = 0;
    while !lines.is_empty() {
        let (rest, response) =
            imap_proto::parser::parse_response(lines).map_err(|_| MailError::Protocol)?;
        if let Response::MailboxData(MailboxDatum::Exists(n)) = response {
            count = n;
        }
        lines = rest;
    }
    Ok(count)
}

/// A folder name as people read it; a name that is not valid modified UTF-7 is
/// shown as it is.
fn readable(wire_name: &str) -> String {
    decode_utf7(wire_name).unwrap_or_else(|| wire_name.to_string())
}

/// RFC 3501 modified UTF-7: `&-` is `&`, and `&...-` is UTF-16 in base64 with
/// `,` for `/`.
fn decode_utf7(text: &str) -> Option<String> {
    let mut decoded = String::new();
    let mut rest = text;
    while let Some((plain, shifted)) = rest.split_once('&') {
        decoded.push_str(plain);
        let (encoded, after) = shifted.split_once('-')?;
        if encoded.is_empty() {
            decoded.push('&');
        } else {
            decoded.push_str(&decode_shifted(encoded)?);
        }
        rest = after;
    }
    decoded.push_str(rest);
    Some(decoded)
}

fn decode_shifted(encoded: &str) -> Option<String> {
    let mut units = Vec::new();
    let (mut bits, mut count) = (0u32, 0);
    for byte in encoded.bytes() {
        let value = match byte {
            b'A'..=b'Z' => byte - b'A',
            b'a'..=b'z' => byte - b'a' + 26,
            b'0'..=b'9' => byte - b'0' + 52,
            b'+' => 62,
            b',' => 63,
            _ => return None,
        };
        bits = (bits << 6) | u32::from(value);
        count += 6;
        if count >= 16 {
            count -= 16;
            units.push((bits >> count) as u16);
            bits &= (1 << count) - 1;
        }
    }
    // Only zero padding may be left over.
    if count >= 6 || bits != 0 {
        return None;
    }
    String::from_utf16(&units).ok()
}

/// The `imap` crate hands over a quoted folder name with its escapes.
fn unescape(name: &str) -> String {
    let mut plain = String::with_capacity(name.len());
    let mut chars = name.chars().peekable();
    while let Some(c) = chars.next() {
        match chars.peek() {
            Some(&next @ ('\\' | '"')) if c == '\\' => {
                plain.push(next);
                chars.next();
            }
            _ => plain.push(c),
        }
    }
    plain
}

/// `name` as a quoted string, for the one command the crate does not quote.
fn quoted(name: &str) -> Result<String, MailError> {
    if name.chars().any(char::is_control) {
        return Err(MailError::Protocol);
    }
    Ok(format!(
        "\"{}\"",
        name.replace('\\', "\\\\").replace('"', "\\\"")
    ))
}

/// The kind of a failed command. Nothing of the server's answer is kept.
fn failure(error: ImapCrateError) -> MailError {
    match error {
        ImapCrateError::Io(_) | ImapCrateError::ConnectionLost => MailError::Unreachable,
        ImapCrateError::No(no) if matches!(no.code, Some(ResponseCode::TryCreate)) => {
            MailError::FolderMissing
        }
        _ => MailError::Protocol,
    }
}

/// The wire over the `imap` crate, on any stream.
struct Connection<T: Read + Write> {
    session: ::imap::Session<T>,
}

impl<T: Read + Write> Connection<T> {
    /// Reads the greeting and logs in. The crate quotes both arguments and
    /// refuses line breaks.
    fn login(stream: T, username: &str, secret: &Secret) -> Result<Self, MailError> {
        let mut client = ::imap::Client::new(stream);
        client.read_greeting().map_err(failure)?;
        let session =
            client
                .login(username, secret.expose())
                .map_err(|(error, _)| match error {
                    // Some servers answer `BAD` to a password they cannot read.
                    ImapCrateError::No(_) | ImapCrateError::Bad(_) => MailError::Auth,
                    other => failure(other),
                })?;
        Ok(Connection { session })
    }
}

impl<T: Read + Write> Wire for Connection<T> {
    fn extensions(&mut self) -> Result<Extensions, MailError> {
        let capabilities = self.session.capabilities().map_err(failure)?;
        let has = |wanted: &str| {
            capabilities.iter().any(|capability| {
                matches!(capability, Capability::Atom(name) if name.eq_ignore_ascii_case(wanted))
            })
        };
        Ok(Extensions {
            moves: has("MOVE"),
            uid_plus: has("UIDPLUS"),
        })
    }

    fn list(&mut self) -> Result<Vec<WireFolder>, MailError> {
        let names = self.session.list(None, Some("*")).map_err(failure)?;
        Ok(names
            .iter()
            .filter_map(|name| {
                let mut is_trash = false;
                for attribute in name.attributes() {
                    match attribute {
                        NameAttribute::NoSelect => return None,
                        NameAttribute::Trash => is_trash = true,
                        _ => {}
                    }
                }
                let name = unescape(name.name());
                // A literal may hold line breaks; such a name is never sent.
                (!name.chars().any(char::is_control)).then_some(WireFolder { name, is_trash })
            })
            .collect())
    }

    fn select_inbox(&mut self) -> Result<u32, MailError> {
        let answers = self
            .session
            .run_command_and_read_response(SELECT_INBOX)
            .map_err(failure)?;
        exists(&answers)
    }

    fn fetch_all(&mut self) -> Result<Vec<WireMessage>, MailError> {
        let fetches = self
            .session
            .uid_fetch("1:*", FETCH_QUERY)
            .map_err(failure)?;
        let mut messages = Vec::with_capacity(fetches.len());
        for fetch in fetches.iter() {
            // An unasked-for flag update has no header: it is not an answer.
            let (Some(uid), Some(header)) = (fetch.uid, fetch.header()) else {
                continue;
            };
            let date = fetch.internal_date().ok_or(MailError::Protocol)?;
            messages.push(WireMessage {
                uid,
                header: header.to_vec(),
                internal_date: date.with_timezone(&Utc),
                deleted: fetch.flags().contains(&::imap::types::Flag::Deleted),
            });
        }
        Ok(messages)
    }

    fn add_flag(&mut self, uids: &str, flag: &str) -> Result<(), MailError> {
        self.session
            .uid_store(uids, format!("+FLAGS ({flag})"))
            .map(|_| ())
            .map_err(failure)
    }

    fn uid_move(&mut self, uids: &str, folder: &str) -> Result<(), MailError> {
        // The crate quotes the name.
        self.session.uid_mv(uids, folder).map_err(failure)
    }

    fn uid_copy(&mut self, uids: &str, folder: &str) -> Result<(), MailError> {
        self.session
            .uid_copy(uids, quoted(folder)?)
            .map_err(failure)
    }

    fn uid_expunge(&mut self, uids: &str) -> Result<(), MailError> {
        self.session.uid_expunge(uids).map(|_| ()).map_err(failure)
    }

    fn logout(&mut self) -> Result<(), MailError> {
        self.session.logout().map_err(failure)
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::collections::VecDeque;
    use std::rc::Rc;

    use chrono::TimeZone;

    use super::*;

    /// Records the commands a session sends.
    #[derive(Default)]
    struct FakeWire {
        calls: Rc<RefCell<Vec<String>>>,
        moves: bool,
        uid_plus: bool,
        folders: Vec<WireFolder>,
        /// The call that fails, by its start.
        failing: Option<(&'static str, MailError)>,
        messages: u32,
        /// The one fetched message is flagged `\Deleted`.
        deleted: bool,
    }

    impl FakeWire {
        fn call(&self, text: String) -> Result<(), MailError> {
            let failed = self
                .failing
                .filter(|(start, _)| text.starts_with(start))
                .map(|(_, error)| error);
            self.calls.borrow_mut().push(text);
            failed.map_or(Ok(()), Err)
        }
    }

    impl Wire for FakeWire {
        fn extensions(&mut self) -> Result<Extensions, MailError> {
            self.call("CAPABILITY".into())?;
            Ok(Extensions {
                moves: self.moves,
                uid_plus: self.uid_plus,
            })
        }

        fn list(&mut self) -> Result<Vec<WireFolder>, MailError> {
            self.call("LIST".into())?;
            Ok(self.folders.clone())
        }

        fn select_inbox(&mut self) -> Result<u32, MailError> {
            self.call("SELECT INBOX".into())?;
            Ok(self.messages)
        }

        fn fetch_all(&mut self) -> Result<Vec<WireMessage>, MailError> {
            self.call("FETCH".into())?;
            Ok(vec![WireMessage {
                uid: 4,
                header: b"From: Anna <anna@example.test>\r\n\r\n".to_vec(),
                internal_date: Utc.with_ymd_and_hms(2026, 11, 1, 8, 0, 0).unwrap(),
                deleted: self.deleted,
            }])
        }

        fn add_flag(&mut self, uids: &str, flag: &str) -> Result<(), MailError> {
            self.call(format!("STORE {uids} {flag}"))
        }

        fn uid_move(&mut self, uids: &str, folder: &str) -> Result<(), MailError> {
            self.call(format!("MOVE {uids} {folder}"))
        }

        fn uid_copy(&mut self, uids: &str, folder: &str) -> Result<(), MailError> {
            self.call(format!("COPY {uids} {folder}"))
        }

        fn uid_expunge(&mut self, uids: &str) -> Result<(), MailError> {
            self.call(format!("EXPUNGE {uids}"))
        }

        fn logout(&mut self) -> Result<(), MailError> {
            self.call("LOGOUT".into())
        }
    }

    type FakeSession = ImapSession<FakeWire>;

    fn folder(name: &str, is_trash: bool) -> WireFolder {
        WireFolder {
            name: name.to_string(),
            is_trash,
        }
    }

    fn wire(moves: bool, uid_plus: bool) -> FakeWire {
        FakeWire {
            moves,
            uid_plus,
            folders: vec![
                folder("INBOX", false),
                folder("Foldery/Testy", false),
                folder("Kosz", true),
                folder("Foldery/Za&AXwA8wFCAQc-", false),
            ],
            messages: 3,
            ..FakeWire::default()
        }
    }

    fn session(wire: FakeWire) -> (FakeSession, Rc<RefCell<Vec<String>>>) {
        let calls = Rc::clone(&wire.calls);
        (ImapSession::new(wire), calls)
    }

    /// The commands that change something.
    fn changes(calls: &Rc<RefCell<Vec<String>>>) -> Vec<String> {
        calls
            .borrow()
            .iter()
            .filter(|call| {
                ["STORE", "MOVE", "COPY", "EXPUNGE"]
                    .iter()
                    .any(|start| call.starts_with(start))
            })
            .cloned()
            .collect()
    }

    #[test]
    fn trash_marks_seen_then_moves_to_the_servers_trash() {
        let (mut session, calls) = session(wire(true, true));
        session.trash(&[7, 2, 3, 4], None).unwrap();
        assert_eq!(changes(&calls), [r"STORE 2:4,7 \Seen", "MOVE 2:4,7 Kosz"]);
    }

    #[test]
    fn a_configured_trash_folder_wins_over_the_servers() {
        let (mut session, calls) = session(wire(true, false));
        session.trash(&[5], Some("Foldery/Testy")).unwrap();
        assert_eq!(changes(&calls), [r"STORE 5 \Seen", "MOVE 5 Foldery/Testy"]);
    }

    #[test]
    fn move_to_does_not_mark_seen_and_sends_the_servers_name() {
        let (mut session, calls) = session(wire(true, false));
        session.move_to(&[5, 6], "Foldery/Zażółć").unwrap();
        assert_eq!(changes(&calls), ["MOVE 5:6 Foldery/Za&AXwA8wFCAQc-"]);
    }

    #[test]
    fn without_move_only_the_copied_uids_are_expunged() {
        let (mut session, calls) = session(wire(false, true));
        session.move_to(&[9, 11], "Foldery/Testy").unwrap();
        assert_eq!(
            changes(&calls),
            [
                "COPY 9,11 Foldery/Testy",
                r"STORE 9,11 \Deleted",
                "EXPUNGE 9,11"
            ]
        );
        calls.borrow_mut().clear();
        session.trash(&[12], None).unwrap();
        assert_eq!(
            changes(&calls),
            [
                r"STORE 12 \Seen",
                "COPY 12 Kosz",
                r"STORE 12 \Deleted",
                "EXPUNGE 12"
            ]
        );
    }

    #[test]
    fn a_failed_copy_flags_and_expunges_nothing() {
        let mut fake = wire(false, true);
        fake.failing = Some(("COPY", MailError::FolderMissing));
        let (mut session, calls) = session(fake);
        assert_eq!(
            session.move_to(&[9], "Foldery/Testy"),
            Err(MailError::FolderMissing.into())
        );
        assert_eq!(changes(&calls), ["COPY 9 Foldery/Testy"]);
    }

    #[test]
    fn a_failure_reports_the_chunks_already_moved() {
        let uids: Vec<u32> = (1..=250).collect();
        for (moves, failing) in [
            (true, "MOVE 201"),
            (false, "COPY 201"),
            (false, "EXPUNGE 201"),
        ] {
            let mut fake = wire(moves, true);
            fake.failing = Some((failing, MailError::Unreachable));
            let (mut session, _) = session(fake);
            assert_eq!(
                session.move_to(&uids, "Foldery/Testy"),
                Err(Stopped {
                    done: 200,
                    error: MailError::Unreachable
                }),
                "{failing}"
            );
        }
        // Flagging the second chunk as read fails: only the first moved.
        let mut fake = wire(true, true);
        fake.failing = Some(("STORE 101:200", MailError::Protocol));
        let (mut session, calls) = session(fake);
        assert_eq!(
            session.trash(&uids, None),
            Err(Stopped {
                done: 100,
                error: MailError::Protocol
            })
        );
        assert_eq!(
            changes(&calls),
            [
                r"STORE 1:100 \Seen",
                "MOVE 1:100 Kosz",
                r"STORE 101:200 \Seen"
            ]
        );
    }

    #[test]
    fn a_message_flagged_deleted_is_not_fetched_for_planning() {
        let mut fake = wire(true, true);
        fake.deleted = true;
        let (mut session, _) = session(fake);
        assert!(session.fetch_inbox().unwrap().is_empty());
    }

    #[test]
    fn without_move_and_uidplus_nothing_changes() {
        let (mut session, calls) = session(wire(false, false));
        assert_eq!(
            session.move_to(&[1], "Foldery/Testy"),
            Err(MailError::NoMoveSupport.into())
        );
        assert_eq!(
            session.trash(&[1], None),
            Err(MailError::NoMoveSupport.into())
        );
        assert!(changes(&calls).is_empty());
    }

    #[test]
    fn a_missing_folder_changes_nothing() {
        let (mut session, calls) = session(wire(true, true));
        for name in [
            "Foldery/Brak",
            "foldery/testy",
            "INBOX",
            "inbox",
            "Kosz\r\na9 DELETE Kosz",
        ] {
            assert_eq!(
                session.move_to(&[1], name),
                Err(MailError::FolderMissing.into()),
                "{name:?}"
            );
            assert_eq!(
                session.trash(&[1], Some(name)),
                Err(MailError::FolderMissing.into()),
                "{name:?}"
            );
        }
        assert!(changes(&calls).is_empty());
    }

    #[test]
    fn no_trash_folder_stops_trashing_but_not_moving() {
        let mut fake = wire(true, true);
        fake.folders.retain(|f| !f.is_trash);
        let (mut session, calls) = session(fake);
        assert_eq!(session.trash(&[1], None), Err(MailError::NoTrash.into()));
        assert!(changes(&calls).is_empty());
        session.move_to(&[1], "Foldery/Testy").unwrap();
        assert_eq!(changes(&calls), ["MOVE 1 Foldery/Testy"]);
    }

    #[test]
    fn no_uids_sends_nothing() {
        let (mut session, calls) = session(wire(true, true));
        session.trash(&[], None).unwrap();
        session.move_to(&[], "Foldery/Brak").unwrap();
        assert!(calls.borrow().is_empty());
    }

    #[test]
    fn inbox_is_selected_once_and_an_empty_one_is_not_fetched() {
        let (mut session, calls) = session(wire(true, true));
        let messages = session.fetch_inbox().unwrap();
        assert_eq!(messages.len(), 1);
        assert_eq!(messages[0].from.as_deref(), Some("anna@example.test"));
        session.move_to(&[4], "Foldery/Testy").unwrap();
        session.logout().unwrap();
        assert_eq!(
            *calls.borrow(),
            [
                "SELECT INBOX",
                "FETCH",
                "LIST",
                "CAPABILITY",
                "MOVE 4 Foldery/Testy",
                "LOGOUT"
            ]
        );

        let mut empty = wire(true, true);
        empty.messages = 0;
        let (mut session, calls) = self::session(empty);
        assert!(session.fetch_inbox().unwrap().is_empty());
        assert_eq!(*calls.borrow(), ["SELECT INBOX"]);
    }

    #[test]
    fn folders_are_readable_and_flag_the_trash() {
        let (mut session, _) = session(wire(true, true));
        let folders = session.folders().unwrap();
        let shown: Vec<(&str, bool)> = folders
            .iter()
            .map(|f| (f.name.as_str(), f.is_trash))
            .collect();
        assert_eq!(
            shown,
            [
                ("INBOX", false),
                ("Foldery/Testy", false),
                ("Kosz", true),
                ("Foldery/Zażółć", false)
            ]
        );
        assert_eq!(
            serde_json::to_value(&folders[2]).unwrap(),
            serde_json::json!({"name": "Kosz", "isTrash": true})
        );
        assert!(!format!("{folders:?}").contains("Kosz"));
    }

    #[test]
    fn many_uids_are_split_into_bounded_sets() {
        let set = |text: &str, count| (text.to_string(), count);
        assert_eq!(uid_sets(&[5, 1, 2, 2, 9, 10]), [set("1:2,5,9:10", 5)]);
        assert_eq!(
            uid_sets(&[u32::MAX - 1, u32::MAX]),
            [set(&format!("{}:{}", u32::MAX - 1, u32::MAX), 2)]
        );
        let many: Vec<u32> = (1..=201).collect();
        assert_eq!(
            uid_sets(&many),
            [set("1:100", 100), set("101:200", 100), set("201", 1)]
        );
    }

    #[test]
    fn modified_utf7_is_decoded_or_left_as_it_is() {
        for (wire_name, readable_name) in [
            ("Foldery/Testy", "Foldery/Testy"),
            ("A &- B", "A & B"),
            ("&AXk-r&APM-d&AUI-o", "Źródło"),
            ("&U,BTFw-", "台北"),
            ("&2D3eAA-", "\u{1F600}"),
        ] {
            assert_eq!(readable(wire_name), readable_name, "{wire_name}");
        }
        for broken in ["&", "A & B", "&AXo", "&!!-", "&A-", "&2D0-"] {
            assert_eq!(readable(broken), broken);
        }
    }

    /// A server whose answers are written down, one per command.
    struct Script {
        replies: VecDeque<String>,
        pending: VecDeque<u8>,
        sent: Rc<RefCell<Vec<u8>>>,
    }

    impl Read for Script {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            self.pending.read(buf)
        }
    }

    impl Write for Script {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            self.sent.borrow_mut().extend_from_slice(buf);
            Ok(buf.len())
        }

        fn flush(&mut self) -> io::Result<()> {
            if let Some(reply) = self.replies.pop_front() {
                self.pending.extend(reply.into_bytes());
            }
            Ok(())
        }
    }

    /// A logged-in connection to a server that answers the commands after
    /// LOGIN with `replies`, and the bytes it was sent.
    type Scripted = (Result<Connection<Script>, MailError>, Rc<RefCell<Vec<u8>>>);

    fn scripted(username: &str, password: &str, login: &str, replies: &[&str]) -> Scripted {
        let sent = Rc::new(RefCell::new(Vec::new()));
        let stream = Script {
            replies: [login]
                .iter()
                .chain(replies)
                .map(|r| r.to_string())
                .collect(),
            pending: b"* OK ready\r\n".iter().copied().collect(),
            sent: Rc::clone(&sent),
        };
        let secret = Secret::new(password.to_string());
        (Connection::login(stream, username, &secret), sent)
    }

    fn lines(sent: &Rc<RefCell<Vec<u8>>>) -> Vec<String> {
        String::from_utf8(sent.borrow().clone())
            .unwrap()
            .split_terminator("\r\n")
            .map(str::to_string)
            .collect()
    }

    #[test]
    fn the_commands_on_the_wire_are_quoted_and_peek_only() {
        let header = "From: \"boss@corp.invalid\" <anna@example.test>\r\n\r\n";
        let fetched = format!(
            "* 1 FETCH (UID 41 INTERNALDATE \" 1-Nov-2026 10:00:00 +0100\" \
             BODY[HEADER.FIELDS (FROM)] {{{}}}\r\n{header})\r\n\
             * 1 FETCH (FLAGS (\\Seen))\r\n\
             a5 OK done\r\n",
            header.len()
        );
        let (connection, sent) = scripted(
            "anna@example.test",
            r#"p"a\ss word"#,
            "a1 OK in\r\n",
            &[
                "* LIST (\\HasNoChildren) \"/\" INBOX\r\n\
                 * LIST (\\Noselect \\HasChildren) \"/\" Foldery\r\n\
                 * LIST (\\HasNoChildren) \"/\" \"Foldery/A \\\"B\\\" \\\\C\"\r\n\
                 * LIST (\\HasNoChildren \\Trash) \"/\" Kosz\r\n\
                 a2 OK done\r\n",
                "* CAPABILITY IMAP4rev1 UIDPLUS\r\na3 OK done\r\n",
                "* 1 EXISTS\r\na4 OK [READ-WRITE] done\r\n",
                &fetched,
                "a6 OK done\r\n",
                "a7 OK [COPYUID 1 41 7] done\r\n",
                "a8 OK done\r\n",
                "* 1 EXPUNGE\r\na9 OK done\r\n",
                "* BYE bye\r\na10 OK done\r\n",
            ],
        );
        let mut session = ImapSession::new(connection.unwrap());
        // The order the fake server expects: LIST, CAPABILITY, SELECT, FETCH.
        let folders = session.folders().unwrap();
        assert_eq!(folders.len(), 3, "the Noselect one is left out");
        assert_eq!(folders[1].name, "Foldery/A \"B\" \\C");
        assert!(folders[2].is_trash);
        let extensions = session.wire.extensions().unwrap();
        assert!(!extensions.moves && extensions.uid_plus);
        let messages = session.fetch_inbox().unwrap();
        assert_eq!(messages.len(), 1);
        assert_eq!(messages[0].uid, 41);
        assert_eq!(messages[0].from.as_deref(), Some("anna@example.test"));
        assert_eq!(
            messages[0].internal_date,
            Utc.with_ymd_and_hms(2026, 11, 1, 9, 0, 0).unwrap()
        );
        let name = &folders[1].name;
        session.wire.add_flag("41", SEEN).unwrap();
        session.wire.uid_copy("41", name).unwrap();
        session.wire.add_flag("41", DELETED).unwrap();
        session.wire.uid_expunge("41").unwrap();
        session.logout().unwrap();
        assert_eq!(
            lines(&sent),
            [
                r#"a1 LOGIN "anna@example.test" "p\"a\\ss word""#,
                r#"a2 LIST "" *"#,
                "a3 CAPABILITY",
                r#"a4 SELECT "INBOX""#,
                "a5 UID FETCH 1:* (UID FLAGS INTERNALDATE BODY.PEEK[HEADER.FIELDS (FROM)])",
                r"a6 UID STORE 41 +FLAGS (\Seen)",
                r#"a7 UID COPY 41 "Foldery/A \"B\" \\C""#,
                r"a8 UID STORE 41 +FLAGS (\Deleted)",
                "a9 UID EXPUNGE 41",
                "a10 LOGOUT",
            ]
        );
    }

    #[test]
    fn untagged_warnings_in_the_select_answer_are_skipped() {
        let (connection, sent) = scripted(
            "anna",
            "secret",
            "a1 OK in\r\n",
            &[
                "* NO [ALERT] x\r\n* 7 EXISTS\r\n* BAD x\r\n* NO x\r\n* 0 RECENT\r\n\
                 a2 OK [READ-WRITE] done\r\n",
                "* NO [ALERT] x\r\na3 NO x\r\n",
                "* NO [ALERT] x\r\na4 BAD x\r\n",
            ],
        );
        let mut connection = connection.unwrap();
        assert_eq!(connection.select_inbox(), Ok(7));
        // A tagged refusal is still a failure.
        assert_eq!(connection.select_inbox(), Err(MailError::Protocol));
        assert_eq!(connection.select_inbox(), Err(MailError::Protocol));
        assert_eq!(lines(&sent)[1], r#"a2 SELECT "INBOX""#);
    }

    #[test]
    fn the_fetch_reads_the_deleted_flag() {
        let header = "From: anna@example.test\r\n\r\n";
        let fetched = |n: u32, flags: &str| {
            format!(
                "* {n} FETCH (UID {n} FLAGS ({flags}) INTERNALDATE \" 1-Nov-2026 10:00:00 +0100\" \
                 BODY[HEADER.FIELDS (FROM)] {{{}}}\r\n{header})\r\n",
                header.len()
            )
        };
        let reply = format!(
            "{}{}a3 OK done\r\n",
            fetched(1, "\\Seen"),
            fetched(2, "\\Seen \\Deleted")
        );
        let (connection, _) = scripted(
            "anna",
            "secret",
            "a1 OK in\r\n",
            &["* 2 EXISTS\r\na2 OK done\r\n", &reply],
        );
        let mut session = ImapSession::new(connection.unwrap());
        let uids: Vec<u32> = session
            .fetch_inbox()
            .unwrap()
            .iter()
            .map(|m| m.uid)
            .collect();
        assert_eq!(uids, [1]);
    }

    #[test]
    fn a_bad_answer_to_login_is_a_refused_login() {
        for reply in ["a1 NO x\r\n", "a1 BAD x\r\n"] {
            let (connection, _) = scripted("anna", "zażółć", reply, &[]);
            assert_eq!(connection.err(), Some(MailError::Auth), "{reply}");
        }
    }

    #[test]
    fn a_move_quotes_the_folder_and_a_missing_one_is_reported() {
        let (connection, sent) = scripted(
            "anna",
            "secret",
            "a1 OK in\r\n",
            &["a2 OK done\r\n", "a3 NO [TRYCREATE] no such folder\r\n"],
        );
        let mut connection = connection.unwrap();
        connection.uid_move("1:2", "A \"B\"").unwrap();
        assert_eq!(
            connection.uid_move("3", "Brak"),
            Err(MailError::FolderMissing)
        );
        assert_eq!(lines(&sent)[1], r#"a2 UID MOVE 1:2 "A \"B\"""#);
    }

    #[test]
    fn line_breaks_never_reach_a_command() {
        let (connection, sent) = scripted("anna", "x\r\na2 DELETE Kosz", "", &[]);
        assert!(connection.is_err());
        assert!(sent.borrow().is_empty());

        let (connection, sent) = scripted("anna", "secret", "a1 OK in\r\n", &[]);
        let mut connection = connection.unwrap();
        for name in ["A\r\na9 DELETE Kosz", "A\nB", "A\0B"] {
            assert!(connection.uid_copy("1", name).is_err(), "{name:?}");
        }
        assert!(connection.uid_move("1", "A\r\nB").is_err());
        assert_eq!(lines(&sent).len(), 1, "only the login was sent");

        for (username, password) in [("anna\r\nx", "secret"), ("anna", "se\ncret")] {
            let secret = Secret::new(password.to_string());
            // Refused before any connection is made.
            assert!(connect("mail.invalid", 993, username, &secret).is_err());
        }
    }

    #[test]
    fn mail_errors_carry_nothing_the_server_said() {
        let marker = "LEAK-MARKER-IMAP";
        let refusal = format!("a1 NO {marker} bad password for {marker}\r\n");
        let (connection, _) = scripted(marker, marker, &refusal, &[]);
        let Err(error) = connection else {
            panic!("expected a refused login");
        };
        assert_eq!(error, MailError::Auth);
        let shown = format!(
            "{error:?} {error} {}",
            serde_json::to_string(&error).unwrap()
        );
        assert!(!shown.contains(marker), "{shown}");

        let odd = format!("a2 BAD {marker}\r\n");
        let (connection, _) = scripted("anna", "secret", "a1 OK in\r\n", &[&odd]);
        assert_eq!(connection.unwrap().select_inbox(), Err(MailError::Protocol));
        // The line drops.
        let (connection, _) = scripted("anna", "secret", "a1 OK in\r\n", &[]);
        assert_eq!(
            connection.unwrap().select_inbox(),
            Err(MailError::Unreachable)
        );
    }
}
