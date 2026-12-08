//! SMTP for the day report. The only code that speaks SMTP.
//!
//! The connection is always encrypted, TLS from the first byte or a required
//! STARTTLS, with certificate verification on. lettre's errors can quote the
//! server or an address, so they are turned into a kind here and dropped: never
//! logged, never returned.

use std::error::Error as _;
use std::net::TcpStream;
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use lettre::message::{Mailbox, MultiPart};
use lettre::transport::smtp::authentication::Credentials;
use lettre::transport::smtp::client::{Tls, TlsParameters};
use lettre::{Address, Message, SmtpTransport, Transport};

use super::{ReportError, ReportMail};
use crate::mail::credentials::Secret;
use crate::settings::SmtpSecurity;

/// Each network step.
const TIMEOUT: Duration = Duration::from_secs(30);
/// The whole send, see [`within`].
const DEADLINE: Duration = Duration::from_secs(120);

/// Who the message is from and to. Work data: no `Debug`.
#[derive(Clone, PartialEq, Eq)]
pub struct Envelope {
    pub from: String,
    pub recipients: Vec<String>,
}

/// The server and the login of the sending mailbox. No `Debug`.
#[derive(Clone, PartialEq, Eq)]
pub struct SmtpAccount {
    pub host: String,
    pub port: u16,
    pub security: SmtpSecurity,
    pub username: String,
    pub password: Secret,
}

/// Sends one composed report. Tests use a fake, never a server.
pub trait ReportTransport {
    fn send(
        &self,
        mail: &ReportMail,
        envelope: &Envelope,
        account: &SmtpAccount,
    ) -> Result<(), ReportError>;
}

/// The real transport: one connection per report.
pub struct SmtpReportTransport;

impl ReportTransport for SmtpReportTransport {
    fn send(
        &self,
        mail: &ReportMail,
        envelope: &Envelope,
        account: &SmtpAccount,
    ) -> Result<(), ReportError> {
        let message = message(mail, envelope)?;
        let transport = transport(account)?;
        within(DEADLINE, move || {
            transport.send(&message).map(drop).map_err(|e| kind_of(&e))
        })
    }
}

/// `multipart/alternative`: the text part first, then the HTML, both UTF-8.
pub(super) fn message(mail: &ReportMail, envelope: &Envelope) -> Result<Message, ReportError> {
    let mut builder = Message::builder()
        .from(mailbox(&envelope.from)?)
        .subject(mail.subject.clone());
    for recipient in &envelope.recipients {
        builder = builder.to(mailbox(recipient)?);
    }
    builder
        .multipart(MultiPart::alternative_plain_html(
            mail.text.clone(),
            mail.html.clone(),
        ))
        .map_err(|_| ReportError::SettingsInvalid)
}

/// An address the settings (or the mailbox username) gave.
fn mailbox(address: &str) -> Result<Mailbox, ReportError> {
    address
        .parse::<Address>()
        .map(|address| Mailbox::new(None, address))
        .map_err(|_| ReportError::SettingsInvalid)
}

/// `builder_dangerous` only so that the TLS mode is set here, explicitly.
fn transport(account: &SmtpAccount) -> Result<SmtpTransport, ReportError> {
    let parameters = TlsParameters::new(account.host.clone()).map_err(|_| ReportError::Tls)?;
    let tls = match account.security {
        SmtpSecurity::Tls => Tls::Wrapper(parameters),
        SmtpSecurity::Starttls => Tls::Required(parameters),
    };
    Ok(SmtpTransport::builder_dangerous(account.host.clone())
        .port(account.port)
        .tls(tls)
        .credentials(Credentials::new(
            account.username.clone(),
            account.password.expose().to_string(),
        ))
        .timeout(Some(TIMEOUT))
        .build())
}

/// Gives up on `work` after `deadline`. lettre sets no read timeout until the
/// implicit TLS handshake is over, so a server that accepts the connection and
/// then stays silent would otherwise hold the send forever.
pub(super) fn within(
    deadline: Duration,
    work: impl FnOnce() -> Result<(), ReportError> + Send + 'static,
) -> Result<(), ReportError> {
    let (done, result) = mpsc::channel();
    thread::spawn(move || {
        // Nobody listens any more after the deadline.
        let _ = done.send(work());
    });
    result
        .recv_timeout(deadline)
        .unwrap_or(Err(ReportError::Connect))
}

fn kind_of(error: &lettre::transport::smtp::Error) -> ReportError {
    // lettre reports a failed handshake as a connection error.
    let mut source = error.source();
    let mut handshake = false;
    while let Some(cause) = source {
        handshake |=
            cause.is::<native_tls::HandshakeError<TcpStream>>() || cause.is::<native_tls::Error>();
        source = cause.source();
    }
    // Only lettre's own fixed sentences are looked at, to tell them apart.
    let client = error
        .is_client()
        .then(|| error.source().map(ToString::to_string).unwrap_or_default());
    classify(
        error.status().map(u16::from),
        error.is_tls() || handshake,
        client.as_deref(),
    )
}

/// `status` is the server's reply code, `client` what lettre itself refused to
/// do. With neither and no TLS failure the connection is at fault.
pub(super) fn classify(status: Option<u16>, tls: bool, client: Option<&str>) -> ReportError {
    match (status, client) {
        (Some(432 | 454 | 530 | 534 | 535 | 538), _) => ReportError::Auth,
        (Some(_), _) => ReportError::Rejected,
        _ if tls => ReportError::Tls,
        (None, Some(text)) if text.contains("STARTTLS") => ReportError::Tls,
        (None, Some(text)) if text.contains("authentication mechanism") => ReportError::Auth,
        (None, Some(_)) => ReportError::Rejected,
        (None, None) => ReportError::Connect,
    }
}
