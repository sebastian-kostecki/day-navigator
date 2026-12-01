//! Taking the bare sender address out of a message's `From` header. Pure.
//!
//! A wrong answer would move the wrong mail, so the parser is strict: it never
//! takes anything from the display name, and anything it is not sure about
//! (several authors, a group, a quoted or literal address, broken quoting) is
//! `None`.

/// The longest address taken.
const ADDRESS_CHARS_MAX: usize = 320;

/// One piece of a header value. `spaced` says that whitespace or a comment came
/// before it.
struct Token {
    kind: Kind,
    spaced: bool,
}

#[derive(PartialEq)]
enum Kind {
    /// A run of ordinary characters, dots included.
    Atom(String),
    /// A quoted string; its content is never looked at.
    Quoted,
    /// One of `< > @ , : ;`.
    Special(char),
}

/// The `local@domain` of the one author in the header block `header` (the
/// answer to `BODY.PEEK[HEADER.FIELDS (FROM)]`), as written there.
pub fn sender_address(header: &[u8]) -> Option<String> {
    // Raw non-UTF-8 bytes are common in display names, which are not read. In an
    // address the replacement character is refused.
    let text = String::from_utf8_lossy(header);
    let value = from_value(&text)?;
    let tokens = tokenize(&value)?;
    let open = tokens.iter().position(|t| t.kind == Kind::Special('<'));
    let address = match open {
        None => &tokens[..],
        Some(open) => {
            // Before `<`: only a display name. An `@`, a list or a group there
            // means this is not one plain author.
            if tokens[..open]
                .iter()
                .any(|t| matches!(t.kind, Kind::Special(_)))
            {
                return None;
            }
            let (last, inside) = tokens[open + 1..].split_last()?;
            if last.kind != Kind::Special('>') {
                return None;
            }
            inside
        }
    };
    addr_spec(address)
}

/// The unfolded value of the only `From` field.
fn from_value(header: &str) -> Option<String> {
    let mut fields: Vec<String> = Vec::new();
    for line in header.split('\n') {
        let line = line.strip_suffix('\r').unwrap_or(line);
        if line.is_empty() {
            break;
        }
        if line.starts_with([' ', '\t']) {
            fields.last_mut()?.push_str(line);
        } else {
            fields.push(line.to_string());
        }
    }
    let mut values = fields.iter().filter_map(|field| {
        let (name, value) = field.split_once(':')?;
        name.trim_end()
            .eq_ignore_ascii_case("From")
            .then_some(value)
    });
    let value = values.next()?;
    if values.next().is_some() {
        return None;
    }
    Some(value.to_string())
}

fn tokenize(value: &str) -> Option<Vec<Token>> {
    let mut tokens = Vec::new();
    let mut chars = value.chars().peekable();
    let mut spaced = false;
    while let Some(c) = chars.next() {
        let kind = match c {
            ' ' | '\t' => {
                spaced = true;
                continue;
            }
            '(' => {
                let mut depth = 1;
                while depth > 0 {
                    match chars.next()? {
                        '(' => depth += 1,
                        ')' => depth -= 1,
                        '\\' => {
                            chars.next()?;
                        }
                        _ => {}
                    }
                }
                spaced = true;
                continue;
            }
            '"' => {
                loop {
                    match chars.next()? {
                        '"' => break,
                        '\\' => {
                            chars.next()?;
                        }
                        _ => {}
                    }
                }
                Kind::Quoted
            }
            '<' | '>' | '@' | ',' | ':' | ';' => Kind::Special(c),
            ')' | '\\' => return None,
            c if c.is_control() => return None,
            c => {
                let mut atom = String::from(c);
                while let Some(&next) = chars.peek() {
                    if next.is_control() || " \t()<>@,:;\"\\".contains(next) {
                        break;
                    }
                    atom.push(next);
                    chars.next();
                }
                Kind::Atom(atom)
            }
        };
        tokens.push(Token { kind, spaced });
        spaced = false;
    }
    Some(tokens)
}

/// Exactly `local @ domain`, written without anything in between.
fn addr_spec(tokens: &[Token]) -> Option<String> {
    let [local, at, domain] = tokens else {
        return None;
    };
    if at.kind != Kind::Special('@') || at.spaced || domain.spaced {
        return None;
    }
    let (Kind::Atom(local), Kind::Atom(domain)) = (&local.kind, &domain.kind) else {
        return None;
    };
    let address = format!("{local}@{domain}");
    let fits = dot_atom(local, "!#$%&'*+-/=?^_`{|}~")
        && dot_atom(domain, "-_")
        && address.chars().count() <= ADDRESS_CHARS_MAX;
    fits.then_some(address)
}

/// Non-empty parts between single dots, of letters, digits and `extra`.
fn dot_atom(text: &str, extra: &str) -> bool {
    text.split('.').all(|part| {
        !part.is_empty()
            && part.chars().all(|c| {
                c.is_ascii_alphanumeric()
                    || extra.contains(c)
                    || (!c.is_ascii() && c.is_alphanumeric())
            })
    })
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;

    fn from(value: &str) -> Option<String> {
        sender_address(format!("From: {value}\r\n\r\n").as_bytes())
    }

    #[test]
    fn the_bare_address_is_taken() {
        for value in [
            "anna@example.test",
            "  anna@example.test  ",
            "<anna@example.test>",
            "< anna@example.test >",
            "Anna Testowa <anna@example.test>",
            "anna@example.test (Anna Testowa)",
            "(first) anna@example.test (and (nested \\) one))",
            "\"Testowa, Anna\" <anna@example.test>",
            "\"boss@corp.invalid\" <anna@example.test>",
            "\"<boss@corp.invalid>\" <anna@example.test>",
            "\"a \\\" <boss@corp.invalid> \\\" b\" <anna@example.test>",
            "boss (boss@corp.invalid) <anna@example.test>",
            "=?utf-8?q?Anna_=C5=BB?= <anna@example.test>",
            "=?utf-8?b?Ym9zc0Bjb3JwLmludmFsaWQ=?= <anna@example.test>",
            "Anna T. Testowa <anna@example.test>",
            "[Sklep] Testowy <anna@example.test>",
            "Zażółć Gęślą <anna@example.test>",
            "<anna@example.test> (trailing comment)",
        ] {
            assert_eq!(from(value).as_deref(), Some("anna@example.test"), "{value}");
        }
    }

    #[test]
    fn the_address_is_returned_as_written() {
        assert_eq!(
            from("Anna.Testowa+sklep@Poczta.Example.Test").as_deref(),
            Some("Anna.Testowa+sklep@Poczta.Example.Test")
        );
        assert_eq!(
            from("zażółć@przykład.test").as_deref(),
            Some("zażółć@przykład.test")
        );
    }

    #[test]
    fn folded_lines_and_the_field_name_case_do_not_matter() {
        for header in [
            "FROM: Anna\r\n <anna@example.test>\r\n\r\n",
            "from:\r\n\tanna@example.test\r\n\r\n",
            "From : anna@example.test\r\n",
            "From: anna@example.test\n\n",
            "From: \"Anna\r\n Testowa\" <anna@example.test>\r\n\r\n",
        ] {
            assert_eq!(
                sender_address(header.as_bytes()).as_deref(),
                Some("anna@example.test"),
                "{header:?}"
            );
        }
        // A display name in some legacy 8-bit charset.
        let header = b"From: \xbf\xf3 \xea <anna@example.test>\r\n\r\n";
        assert_eq!(sender_address(header).as_deref(), Some("anna@example.test"));
        // The same bytes inside the address are not guessed at.
        let header = b"From: ann\xbf@example.test\r\n\r\n";
        assert_eq!(sender_address(header), None);
    }

    #[test]
    fn anything_unsure_is_no_address() {
        for value in [
            "",
            "Anna Testowa",
            "undisclosed-recipients:;",
            "<>",
            // The display name must never be taken as the address.
            "boss@corp.invalid <anna@example.test>",
            "<boss@corp.invalid> <anna@example.test>",
            "<boss@corp.invalid> anna@example.test",
            "anna@example.test <boss@corp.invalid> x",
            "\"boss@corp.invalid\"",
            "\"<boss@corp.invalid>\"",
            "(boss@corp.invalid)",
            // Several authors and groups.
            "anna@example.test, jan@example.test",
            "Anna <anna@example.test>, Jan <jan@example.test>",
            "Testowa, Anna <anna@example.test>",
            "Zespol: anna@example.test;",
            // Broken quoting, brackets and comments.
            "\"Anna <anna@example.test>",
            "Anna <anna@example.test",
            "Anna anna@example.test>",
            "(Anna <anna@example.test>",
            "anna@example.test)",
            "Anna \\<anna@example.test>",
            "<<anna@example.test>>",
            // Not a plain `local@domain`.
            "anna",
            "anna@",
            "@example.test",
            "anna@@example.test",
            "anna@one@example.test",
            "anna @example.test",
            "anna@ example.test",
            "anna(x)@example.test",
            "anna.@example.test",
            ".anna@example.test",
            "an..na@example.test",
            "anna@example..test",
            "anna@example.test.",
            "anna@[192.0.2.1]",
            "\"boss@corp.invalid\"@example.test",
            "<@relay.invalid:anna@example.test>",
            "=?utf-8?q?anna=40example.test?=",
            "anna@exa\u{202e}mple.test",
            "anna@example.test\u{0}",
        ] {
            assert_eq!(from(value), None, "{value:?}");
        }
        assert_eq!(from(&format!("{}@example.test", "a".repeat(320))), None);
    }

    #[test]
    fn a_missing_or_repeated_field_is_no_address() {
        for header in [
            "",
            "\r\n",
            "Subject: anna@example.test\r\n\r\n",
            "X-From: anna@example.test\r\n\r\n",
            "From: anna@example.test\r\nFrom: jan@example.test\r\n\r\n",
            " From: anna@example.test\r\n\r\n",
            // After the blank line it is not a header any more.
            "\r\nFrom: anna@example.test\r\n",
        ] {
            assert_eq!(sender_address(header.as_bytes()), None, "{header:?}");
        }
    }

    proptest! {
        #[test]
        fn a_quoted_display_name_never_changes_the_address(name in "[ -~]{0,40}") {
            let quoted = name.replace('\\', "\\\\").replace('"', "\\\"");
            prop_assert_eq!(
                from(&format!("\"{quoted}\" <anna@example.test>")),
                Some("anna@example.test".to_string())
            );
        }

        #[test]
        fn any_header_either_parses_or_is_none(
            header in proptest::collection::vec(any::<u8>(), 0..200),
        ) {
            if let Some(address) = sender_address(&header) {
                prop_assert_eq!(address.matches('@').count(), 1);
                prop_assert!(!address.contains(['<', '>', ' ', '"', ',']));
            }
        }
    }
}
