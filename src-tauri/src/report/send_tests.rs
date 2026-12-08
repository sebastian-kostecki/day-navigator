//! Sending, on invented data: a temp store, `FakeCredentials` and a fake
//! transport. The SMTP tests talk to a scripted listener on the loopback
//! address, never to a real server.

use std::cell::{Cell, RefCell};
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use chrono::{NaiveDate, NaiveDateTime};
use serde_json::{Value, json};
use tempfile::TempDir;

use super::send::{SendContext, SendGuard, SentReport, send, within};
use super::smtp::{Envelope, ReportTransport, SmtpAccount, SmtpReportTransport, classify, message};
use super::{ReportError, ReportMail, SendReportInput, preview};
use crate::events::{EventView, list_today};
use crate::mail::credentials::{CredentialStore, FakeCredentials, Secret, credential_key};
use crate::own_tasks::{self, OwnTaskInput};
use crate::settings::SmtpSecurity;
use crate::space::Space;
use crate::store::{StoreError, StoreHandle};
use crate::todo;

fn day() -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 11, 3).unwrap()
}

fn at(h: u32, m: u32) -> NaiveDateTime {
    day().and_hms_opt(h, m, 0).unwrap()
}

fn settings_json() -> Value {
    json!({
        "version": 1,
        "mail": {"mailboxes": [{
            "label": "Testowa", "host": "imap.example.test", "port": 993,
            "username": "anna@example.test", "enabled": false
        }]},
        "report": {
            // Another case than in `mail`: the mailbox is still the same one.
            "mailbox": {"host": "IMAP.example.test", "username": "Anna@example.test"},
            "smtpHost": "smtp.example.test", "smtpPort": 587, "security": "starttls",
            "from": null,
            "recipients": ["lead@example.test", "jan@example.test"],
            "subject": "Raport: {date}", "footer": "Anna"
        }
    })
}

/// A temp store whose list has one ticked and one open own work task.
struct Fixture {
    _tmp: TempDir,
    settings_path: PathBuf,
    store: StoreHandle,
    credentials: FakeCredentials,
    guard: SendGuard,
    done_id: i64,
    open_id: i64,
}

impl Fixture {
    fn new() -> Self {
        let tmp = tempfile::tempdir().unwrap();
        let settings_path = tmp.path().join("settings.json");
        fs::write(&settings_path, settings_json().to_string()).unwrap();
        let store = StoreHandle::new(Some(tmp.path().join("data")));
        let ids = store
            .with_store(day(), |s| {
                let mut ids = Vec::new();
                for title in ["zrobione", "otwarte"] {
                    let input = OwnTaskInput {
                        space: Space::Work,
                        title: title.into(),
                        note: String::new(),
                        due: None,
                        priority: None,
                    };
                    let task = own_tasks::add(s, &input, at(7, 0)).unwrap().id;
                    todo::add_own(s, task, day(), at(8, 0), Ok(5)).unwrap();
                    ids.push(task);
                }
                s.write(|tx| own_tasks::set_done_in(tx, ids[0], true, at(8, 30)))
                    .unwrap();
                let list = todo::list(s, day(), at(8, 30), Ok(5)).unwrap();
                Ok::<_, StoreError>(list.items.iter().map(|i| i.id).collect::<Vec<_>>())
            })
            .unwrap();
        let credentials = FakeCredentials::default();
        credentials
            .set(
                &credential_key("imap.example.test", "anna@example.test"),
                &Secret::new("invented-password".into()),
            )
            .unwrap();
        Fixture {
            _tmp: tmp,
            settings_path,
            store,
            credentials,
            guard: SendGuard::new(()),
            done_id: ids[0],
            open_id: ids[1],
        }
    }

    fn write_settings(&self, change: impl FnOnce(&mut Value)) {
        let mut settings = settings_json();
        change(&mut settings);
        fs::write(&self.settings_path, settings.to_string()).unwrap();
    }

    /// Of a preview taken now; empty when there can be none.
    fn token(&self) -> String {
        self.store
            .with_store(day(), |s| preview(s, Some(&self.settings_path), at(17, 0)))
            .map(|p| p.preview_token)
            .unwrap_or_default()
    }

    fn send(
        &self,
        transport: &dyn ReportTransport,
        today_ids: &[i64],
    ) -> Result<SentReport, ReportError> {
        self.send_seen(transport, today_ids, self.token())
    }

    /// Sends what was previewed as `preview_token`.
    fn send_seen(
        &self,
        transport: &dyn ReportTransport,
        today_ids: &[i64],
        preview_token: String,
    ) -> Result<SentReport, ReportError> {
        // Composed at 17:00, sent at 17:01.
        let minute = Cell::new(0);
        let clock = || {
            let now = at(17, minute.get());
            minute.set(1);
            now
        };
        let context = SendContext {
            guard: &self.guard,
            store: &self.store,
            settings_path: Some(&self.settings_path),
            credentials: &self.credentials,
            transport,
            clock: &clock,
        };
        let input = SendReportInput {
            today_ids: today_ids.to_vec(),
            preview_token,
        };
        send(context, &input)
    }

    fn sent_events(&self) -> Vec<EventView> {
        self.store
            .with_store(day(), |s| {
                Ok::<_, StoreError>(list_today(s, day()).unwrap().events)
            })
            .unwrap()
            .into_iter()
            .map(|e| e.event)
            .filter(|e| matches!(e, EventView::ReportSent { .. }))
            .collect()
    }
}

type Sent = (ReportMail, Envelope, SmtpAccount);

#[derive(Default)]
struct FakeTransport {
    failure: Option<ReportError>,
    sent: RefCell<Vec<Sent>>,
}

impl ReportTransport for FakeTransport {
    fn send(
        &self,
        mail: &ReportMail,
        envelope: &Envelope,
        account: &SmtpAccount,
    ) -> Result<(), ReportError> {
        self.sent
            .borrow_mut()
            .push((mail.clone(), envelope.clone(), account.clone()));
        self.failure.clone().map_or(Ok(()), Err)
    }
}

/// The send is refused as `kind`, nothing reaches the transport and no event.
fn refused(fixture: &Fixture, today_ids: &[i64], kind: &str) {
    let transport = FakeTransport::default();
    let error = fixture.send(&transport, today_ids).unwrap_err();
    assert_eq!(error.kind(), kind);
    assert!(transport.sent.borrow().is_empty(), "{kind}: sent anyway");
    assert!(fixture.sent_events().is_empty(), "{kind}: recorded");
}

#[test]
fn without_a_report_block_a_mailbox_or_a_password_nothing_is_sent() {
    let mut fixture = Fixture::new();
    let ids = [fixture.done_id];
    fixture.write_settings(|s| s["report"] = Value::Null);
    refused(&fixture, &ids, "NotConfigured");
    fixture.write_settings(|s| s["report"] = json!({}));
    refused(&fixture, &ids, "SettingsInvalid");
    fixture.write_settings(|s| s["mail"] = json!("nope"));
    refused(&fixture, &ids, "MailInvalid");
    fixture.write_settings(|s| s["mail"] = Value::Null);
    refused(&fixture, &ids, "MailboxMissing");
    fixture.write_settings(|s| s["report"]["mailbox"]["host"] = json!("imap2.example.test"));
    refused(&fixture, &ids, "MailboxMissing");
    fixture.write_settings(|_| {});
    fixture.credentials = FakeCredentials::default();
    refused(&fixture, &ids, "NoPassword");
    fixture.credentials = FakeCredentials::failing();
    refused(&fixture, &ids, "NoPassword");
}

#[test]
fn a_stale_or_empty_selection_sends_nothing() {
    let fixture = Fixture::new();
    refused(&fixture, &[fixture.done_id, 999], "StaleSelection");
    fixture
        .store
        .with_store(day(), |s| {
            for id in [fixture.done_id, fixture.open_id] {
                todo::remove(s, id, day(), at(9, 0)).unwrap();
            }
            Ok::<_, StoreError>(())
        })
        .unwrap();
    refused(&fixture, &[fixture.done_id], "StaleSelection");
    refused(&fixture, &[], "Empty");
}

#[test]
fn a_report_that_changed_since_its_preview_is_not_sent() {
    let fixture = Fixture::new();
    let transport = FakeTransport::default();
    let refused_as_stale = |token: String| {
        let error = fixture
            .send_seen(&transport, &[fixture.done_id], token)
            .unwrap_err();
        assert_eq!(error.kind(), "StaleSelection");
    };

    let seen = fixture.token();
    fixture.write_settings(|s| s["report"]["footer"] = json!("Jan"));
    refused_as_stale(seen);

    // The open row is finished after the preview, so it would drop out.
    let seen = fixture.token();
    fixture
        .store
        .with_store(day(), |s| {
            s.write(|tx| own_tasks::set_done_in(tx, 2, true, at(9, 0)))
                .unwrap();
            Ok::<_, StoreError>(())
        })
        .unwrap();
    refused_as_stale(seen);
    assert!(transport.sent.borrow().is_empty());
}

#[test]
fn a_second_send_while_one_is_running_is_busy() {
    let fixture = Fixture::new();
    let held = fixture.guard.lock().unwrap();
    refused(&fixture, &[fixture.done_id], "Busy");
    drop(held);
    let transport = FakeTransport::default();
    fixture.send(&transport, &[fixture.done_id]).unwrap();
}

#[test]
fn each_transport_failure_passes_through_and_records_nothing() {
    let fixture = Fixture::new();
    for failure in [
        ReportError::Connect,
        ReportError::Tls,
        ReportError::Auth,
        ReportError::Rejected,
        ReportError::TryLater,
    ] {
        let transport = FakeTransport {
            failure: Some(failure.clone()),
            ..FakeTransport::default()
        };
        let error = fixture.send(&transport, &[fixture.done_id]).unwrap_err();
        assert_eq!(error.kind(), failure.kind());
        assert_eq!(transport.sent.borrow().len(), 1, "no retry");
        assert!(fixture.sent_events().is_empty());
    }
}

#[test]
fn a_send_records_one_event_with_the_counts() {
    let fixture = Fixture::new();
    let transport = FakeTransport::default();
    let sent = fixture
        .send(&transport, &[fixture.done_id, fixture.open_id])
        .unwrap();
    assert_eq!(sent.sent_at, "17:01");
    assert_eq!(
        serde_json::to_value(&sent).unwrap(),
        json!({"sentAt": "17:01"})
    );
    assert_eq!(
        fixture.sent_events(),
        [EventView::ReportSent {
            title: "Raport: 1 zrobione, 1 dalej".to_string()
        }]
    );

    let sent = transport.sent.borrow();
    let (mail, envelope, account) = &sent[0];
    assert_eq!(sent.len(), 1);
    assert_eq!(mail.subject, "Raport: 03.11.2026");
    assert_eq!(envelope.from, "anna@example.test");
    assert_eq!(
        envelope.recipients,
        ["lead@example.test", "jan@example.test"]
    );
    assert_eq!(account.host, "smtp.example.test");
    assert_eq!(account.port, 587);
    assert_eq!(account.security, SmtpSecurity::Starttls);
    assert_eq!(account.username, "anna@example.test");
    assert_eq!(account.password.expose(), "invented-password");

    let last = fixture
        .store
        .with_store(day(), |s| {
            preview(s, Some(&fixture.settings_path), at(18, 0))
        })
        .unwrap()
        .last_sent_at;
    assert_eq!(last.as_deref(), Some("17:01"));
}

#[test]
fn the_configured_from_replaces_the_username() {
    let fixture = Fixture::new();
    fixture.write_settings(|s| s["report"]["from"] = json!("raport@example.test"));
    let transport = FakeTransport::default();
    fixture.send(&transport, &[fixture.done_id]).unwrap();
    let sent = transport.sent.borrow();
    assert_eq!(sent[0].1.from, "raport@example.test");
    assert_eq!(sent[0].2.username, "anna@example.test");
}

/// A transport that breaks the event log while "sending". It also needs the
/// store lock, so the send must not hold it.
struct BreaksTheLog<'a>(&'a StoreHandle);

impl ReportTransport for BreaksTheLog<'_> {
    fn send(&self, _: &ReportMail, _: &Envelope, _: &SmtpAccount) -> Result<(), ReportError> {
        self.0.with_store(day(), |s| {
            s.write(|tx| Ok::<_, StoreError>(tx.execute_batch("DROP TABLE events")?))
        })?;
        Ok(())
    }
}

#[test]
fn a_failed_event_write_does_not_fail_the_send() {
    let fixture = Fixture::new();
    let transport = BreaksTheLog(&fixture.store);
    let sent = fixture.send(&transport, &[fixture.open_id]).unwrap();
    assert_eq!(sent.sent_at, "17:01");
}

fn invented_mail() -> ReportMail {
    ReportMail {
        subject: "Report".into(),
        html: "<p>html-body</p>".into(),
        text: "text-body".into(),
        done_count: 1,
        next_count: 0,
    }
}

fn invented_envelope() -> Envelope {
    Envelope {
        from: "anna@example.test".into(),
        recipients: vec!["lead@example.test".into(), "jan@example.test".into()],
    }
}

#[test]
fn the_message_has_both_parts_text_first() {
    let built = message(&invented_mail(), &invented_envelope()).unwrap();
    let envelope = built.envelope();
    assert_eq!(envelope.from().unwrap().to_string(), "anna@example.test");
    let to: Vec<String> = envelope.to().iter().map(ToString::to_string).collect();
    assert_eq!(to, ["lead@example.test", "jan@example.test"]);
    let raw = String::from_utf8(built.formatted()).unwrap();
    for header in [
        "From: anna@example.test",
        "lead@example.test",
        "Subject: Report",
        "Message-ID: <",
        "Content-Type: multipart/alternative",
    ] {
        assert!(raw.contains(header), "{header}");
    }
    let place = |needle: &str| raw.find(needle).unwrap_or_else(|| panic!("{needle}"));
    assert!(place("text/plain; charset=utf-8") < place("text-body"));
    assert!(place("text-body") < place("text/html; charset=utf-8"));
    assert!(place("text/html; charset=utf-8") < place("<p>html-body</p>"));
    assert!(!raw.contains("Cc:") && !raw.contains("Bcc:"));
}

#[test]
fn an_address_lettre_cannot_use_is_a_settings_problem() {
    // A mailbox username need not be an address.
    let envelope = Envelope {
        from: "anna".into(),
        ..invented_envelope()
    };
    assert!(matches!(
        message(&invented_mail(), &envelope),
        Err(ReportError::SettingsInvalid)
    ));
}

#[test]
fn smtp_never_turns_off_tls_or_certificate_checks() {
    let source = include_str!("smtp.rs");
    for forbidden in [
        "dangerous_accept_invalid",
        "Tls::None",
        "Tls::Opportunistic",
    ] {
        assert!(!source.contains(forbidden), "{forbidden}");
    }
    // The builder starts without TLS, so the mode must be set.
    for required in [".tls(tls)", "Tls::Wrapper(", "Tls::Required("] {
        assert!(source.contains(required), "{required}");
    }
}

#[test]
fn smtp_failures_map_to_a_kind() {
    let kind = |status, tls, client| classify(status, tls, client).kind();
    for code in [432, 530, 534, 535, 538] {
        assert_eq!(kind(Some(code), false, None), "Auth", "{code}");
    }
    for code in [421, 450, 451, 454] {
        assert_eq!(kind(Some(code), false, None), "TryLater", "{code}");
    }
    for code in [550, 553, 554] {
        assert_eq!(kind(Some(code), false, None), "Rejected", "{code}");
    }
    assert_eq!(kind(None, true, None), "Tls");
    let no_starttls = Some("STARTTLS is not supported on this server");
    assert_eq!(kind(None, false, no_starttls), "Tls");
    let no_mechanism = Some("No compatible authentication mechanism was found");
    assert_eq!(kind(None, false, no_mechanism), "Auth");
    assert_eq!(kind(None, false, Some("anything else")), "Rejected");
    assert_eq!(kind(None, false, None), "Connect");
}

/// A listener that greets one client with `greeting` and answers each line with
/// `reply`. Returns its port and the lines the client sent.
fn scripted(greeting: &'static str, reply: &'static str) -> (u16, JoinHandle<Vec<String>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let server = thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        stream.write_all(greeting.as_bytes()).unwrap();
        let mut reader = BufReader::new(stream.try_clone().unwrap());
        let mut lines = Vec::new();
        let mut line = String::new();
        while reader.read_line(&mut line).is_ok_and(|read| read > 0) {
            lines.push(line.trim_end().to_string());
            line.clear();
            if stream.write_all(reply.as_bytes()).is_err() {
                break;
            }
        }
        lines
    });
    (port, server)
}

fn smtp_send(port: u16, security: SmtpSecurity) -> Result<(), ReportError> {
    let account = SmtpAccount {
        host: "127.0.0.1".into(),
        port,
        security,
        username: "anna@example.test".into(),
        password: Secret::new("invented-password".into()),
    };
    SmtpReportTransport.send(&invented_mail(), &invented_envelope(), &account)
}

#[test]
fn a_server_without_starttls_gets_no_login_and_no_mail() {
    let (port, server) = scripted("220 fake\r\n", "250 fake\r\n");
    let error = smtp_send(port, SmtpSecurity::Starttls).unwrap_err();
    assert_eq!(error.kind(), "Tls");
    let lines = server.join().unwrap();
    assert!(lines[0].starts_with("EHLO "), "{lines:?}");
    assert!(
        lines
            .iter()
            .all(|l| !l.starts_with("AUTH") && !l.starts_with("MAIL")),
        "{lines:?}"
    );
}

#[test]
fn a_failed_handshake_is_a_tls_failure() {
    let (port, server) = scripted("220 plaintext, not TLS\r\n", "500 no\r\n");
    let error = smtp_send(port, SmtpSecurity::Tls).unwrap_err();
    assert_eq!(error.kind(), "Tls");
    server.join().unwrap();
}

#[test]
fn a_refusal_and_a_closed_port_map_to_their_kinds() {
    for (greeting, kind) in [("554 no\r\n", "Rejected"), ("535 no\r\n", "Auth")] {
        let (port, server) = scripted(greeting, "221 bye\r\n");
        let error = smtp_send(port, SmtpSecurity::Starttls).unwrap_err();
        assert_eq!(error.kind(), kind);
        server.join().unwrap();
    }
    // Bound and dropped, so nothing listens there.
    let port = TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    let error = smtp_send(port, SmtpSecurity::Starttls).unwrap_err();
    assert_eq!(error.kind(), "Connect");
}

#[test]
fn a_send_that_never_ends_is_given_up() {
    let (release, wait) = std::sync::mpsc::channel::<()>();
    let stuck = within(Duration::from_millis(20), move || {
        let _ = wait.recv();
        Ok(())
    });
    assert!(matches!(stuck, Err(ReportError::Connect)));
    drop(release);
    assert!(within(Duration::from_secs(5), || Ok(())).is_ok());
}

/// A transport that "sends" until it is released.
struct Slow(Receiver<()>);

impl ReportTransport for Slow {
    fn send(&self, _: &ReportMail, _: &Envelope, _: &SmtpAccount) -> Result<(), ReportError> {
        let _ = self.0.recv();
        Ok(())
    }
}

#[test]
fn a_given_up_send_stays_busy_and_is_recorded_when_it_ends() {
    let fixture = Arc::new(Fixture::new());
    let (release, wait) = mpsc::channel::<()>();
    let (finished, ended) = mpsc::channel::<()>();
    let worker = Arc::clone(&fixture);
    let given_up = within(Duration::from_secs(1), move || {
        let sent = worker.send(&Slow(wait), &[worker.done_id]);
        finished.send(()).unwrap();
        sent
    });
    assert!(matches!(given_up, Err(ReportError::Connect)));
    refused(&fixture, &[fixture.done_id], "Busy");

    drop(release);
    ended.recv_timeout(Duration::from_secs(5)).unwrap();
    assert_eq!(fixture.sent_events().len(), 1);
}
