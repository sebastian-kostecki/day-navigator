//! Matching a sender address against a pattern and planning one action per
//! message. Pure: no IO, no clock.
//!
//! Addresses, patterns and folder names are work data: `Debug` shows none of
//! them.

use std::fmt;

use chrono::{DateTime, Days, Utc};

/// Move to Trash what `from` matches, optionally only once it is old enough.
#[derive(Clone, PartialEq, Eq)]
pub struct DeleteRule {
    pub from: String,
    /// `None` deletes whatever the age.
    pub older_than_days: Option<u32>,
}

/// Move to `folder` what `from` matches.
#[derive(Clone, PartialEq, Eq)]
pub struct MoveRule {
    pub from: String,
    pub folder: String,
}

/// The rules of one mailbox. The order of each list is significant.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct Rules {
    pub delete_rules: Vec<DeleteRule>,
    pub move_rules: Vec<MoveRule>,
}

/// What a pass knows about one INBOX message.
#[derive(Clone, PartialEq, Eq)]
pub struct FetchedMessage {
    pub uid: u32,
    /// The bare `local@domain` of the sender, without the display name; `None`
    /// when the header holds no parseable address.
    pub from: Option<String>,
    pub internal_date: DateTime<Utc>,
}

/// Where one message goes. `rule_index` is the position in its rule list.
#[derive(Clone, PartialEq, Eq)]
pub enum Target {
    Trash { rule_index: usize },
    Move { rule_index: usize, folder: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Action {
    pub uid: u32,
    pub target: Target,
}

impl fmt::Debug for DeleteRule {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("DeleteRule(..)")
    }
}

impl fmt::Debug for MoveRule {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("MoveRule(..)")
    }
}

impl fmt::Debug for Rules {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Rules(..)")
    }
}

impl fmt::Debug for FetchedMessage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "FetchedMessage(uid {}, ..)", self.uid)
    }
}

impl fmt::Debug for Target {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Target::Trash { rule_index } => write!(f, "Trash(rule {rule_index})"),
            Target::Move { rule_index, .. } => write!(f, "Move(rule {rule_index}, ..)"),
        }
    }
}

fn folded(text: &str) -> Vec<char> {
    text.chars().flat_map(char::to_lowercase).collect()
}

/// Whether the sender `address` fits `pattern`, ignoring case. `*` stands for
/// any run of characters (none included) and `?` for exactly one; without them
/// the match is exact.
pub fn matches(pattern: &str, address: &str) -> bool {
    let (pattern, address) = (folded(pattern), folded(address));
    let (mut p, mut a) = (0, 0);
    // The last `*` and how far into the address it reaches so far.
    let mut star: Option<(usize, usize)> = None;
    while a < address.len() {
        match pattern.get(p) {
            Some('*') => {
                star = Some((p, a));
                p += 1;
            }
            Some(&c) if c == '?' || c == address[a] => {
                p += 1;
                a += 1;
            }
            _ => {
                let Some((at, reach)) = star else {
                    return false;
                };
                star = Some((at, reach + 1));
                p = at + 1;
                a = reach + 1;
            }
        }
    }
    pattern[p..].iter().all(|&c| c == '*')
}

/// Whether `date` is more than `days` days before `now`; exactly `days` is not.
fn older_than(date: DateTime<Utc>, days: u32, now: DateTime<Utc>) -> bool {
    now.checked_sub_days(Days::new(u64::from(days)))
        .is_some_and(|limit| date < limit)
}

fn target_of(
    address: &str,
    date: DateTime<Utc>,
    rules: &Rules,
    now: DateTime<Utc>,
) -> Option<Target> {
    let delete = rules.delete_rules.iter().position(|rule| {
        matches(&rule.from, address)
            && rule
                .older_than_days
                .is_none_or(|days| older_than(date, days, now))
    });
    if let Some(rule_index) = delete {
        return Some(Target::Trash { rule_index });
    }
    rules
        .move_rules
        .iter()
        .enumerate()
        .find(|(_, rule)| matches(&rule.from, address))
        .map(|(rule_index, rule)| Target::Move {
            rule_index,
            folder: rule.folder.clone(),
        })
}

/// At most one action per message, in the order of `messages`: the first delete
/// rule that matches and whose age condition holds, else the first matching
/// move rule. A message without a parseable sender gets none.
pub fn plan(messages: &[FetchedMessage], rules: &Rules, now: DateTime<Utc>) -> Vec<Action> {
    messages
        .iter()
        .filter_map(|message| {
            let address = message.from.as_deref().filter(|a| a.contains('@'))?;
            target_of(address, message.internal_date, rules, now).map(|target| Action {
                uid: message.uid,
                target,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use chrono::{TimeDelta, TimeZone};
    use proptest::prelude::*;

    use super::*;

    fn now() -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 12, 1, 12, 0, 0).unwrap()
    }

    fn message(uid: u32, from: Option<&str>, age: TimeDelta) -> FetchedMessage {
        FetchedMessage {
            uid,
            from: from.map(str::to_string),
            internal_date: now() - age,
        }
    }

    fn delete(from: &str, older_than_days: Option<u32>) -> DeleteRule {
        DeleteRule {
            from: from.to_string(),
            older_than_days,
        }
    }

    fn moved(from: &str, folder: &str) -> MoveRule {
        MoveRule {
            from: from.to_string(),
            folder: folder.to_string(),
        }
    }

    fn trash(uid: u32, rule_index: usize) -> Action {
        Action {
            uid,
            target: Target::Trash { rule_index },
        }
    }

    fn to_folder(uid: u32, rule_index: usize, folder: &str) -> Action {
        Action {
            uid,
            target: Target::Move {
                rule_index,
                folder: folder.to_string(),
            },
        }
    }

    #[test]
    fn exact_patterns_and_wildcards() {
        for (pattern, address) in [
            ("anna@example.test", "anna@example.test"),
            ("Anna@Example.Test", "ANNA@example.test"),
            ("*@example.test", "anna@example.test"),
            ("anna@*", "anna@example.test"),
            ("*news*", "daily.news@example.test"),
            ("ann?@example.test", "anna@example.test"),
            ("*", ""),
            ("a*a*a@example.test", "abacada@example.test"),
            ("zażółć@example.test", "ZAŻÓŁĆ@example.test"),
        ] {
            assert!(matches(pattern, address), "{pattern} / {address}");
        }
        for (pattern, address) in [
            ("anna@example.test", "anna@example.tes"),
            ("anna@example.test", "joanna@example.test"),
            ("*@example.test", "anna@example.test.invalid"),
            ("ann?@example.test", "ann@example.test"),
            ("?", ""),
            ("", "anna@example.test"),
            // Dots are literal, not "any character".
            ("anna@example.test", "anna@exampleXtest"),
        ] {
            assert!(!matches(pattern, address), "{pattern} / {address}");
        }
    }

    #[test]
    fn the_first_matching_delete_rule_wins_over_every_move_rule() {
        let rules = Rules {
            delete_rules: vec![
                delete("*@shop.example.test", None),
                delete("news@shop.example.test", None),
            ],
            move_rules: vec![moved("*", "Foldery/Testy")],
        };
        let messages = [
            message(1, Some("news@shop.example.test"), TimeDelta::zero()),
            message(2, Some("anna@example.test"), TimeDelta::zero()),
        ];
        assert_eq!(
            plan(&messages, &rules, now()),
            [trash(1, 0), to_folder(2, 0, "Foldery/Testy")]
        );
    }

    #[test]
    fn the_first_matching_move_rule_wins() {
        let rules = Rules {
            delete_rules: Vec::new(),
            move_rules: vec![
                moved("jan@example.test", "Foldery/Jan"),
                moved("*@example.test", "Foldery/Testy"),
                moved("anna@example.test", "Foldery/Anna"),
            ],
        };
        let messages = [message(7, Some("anna@example.test"), TimeDelta::zero())];
        assert_eq!(
            plan(&messages, &rules, now()),
            [to_folder(7, 1, "Foldery/Testy")]
        );
    }

    #[test]
    fn a_delete_rule_too_young_to_apply_lets_the_next_rule_decide() {
        let rules = Rules {
            delete_rules: vec![
                delete("anna@example.test", Some(30)),
                delete("anna@example.test", Some(5)),
            ],
            move_rules: vec![moved("anna@example.test", "Foldery/Testy")],
        };
        let from = Some("anna@example.test");
        let messages = [
            message(1, from, TimeDelta::days(31)),
            message(2, from, TimeDelta::days(6)),
            message(3, from, TimeDelta::days(1)),
        ];
        assert_eq!(
            plan(&messages, &rules, now()),
            [trash(1, 0), trash(2, 1), to_folder(3, 0, "Foldery/Testy")]
        );
    }

    #[test]
    fn exactly_n_days_old_is_not_yet_older() {
        let rules = Rules {
            delete_rules: vec![delete("*", Some(30))],
            move_rules: Vec::new(),
        };
        let from = Some("anna@example.test");
        let second = TimeDelta::seconds(1);
        let messages = [
            message(1, from, TimeDelta::days(30) - second),
            message(2, from, TimeDelta::days(30)),
            message(3, from, TimeDelta::days(30) + second),
        ];
        assert_eq!(plan(&messages, &rules, now()), [trash(3, 0)]);
    }

    #[test]
    fn no_sender_or_no_matching_rule_is_no_action() {
        let rules = Rules {
            delete_rules: vec![delete("*", None)],
            move_rules: vec![moved("*", "Foldery/Testy")],
        };
        let messages = [
            message(1, None, TimeDelta::days(1)),
            message(2, Some(""), TimeDelta::days(1)),
            message(3, Some("undisclosed recipients"), TimeDelta::days(1)),
        ];
        assert_eq!(plan(&messages, &rules, now()), []);
        let other = [message(4, Some("anna@example.test"), TimeDelta::zero())];
        assert_eq!(plan(&other, &Rules::default(), now()), []);
    }

    #[test]
    fn debug_shows_no_address_pattern_or_folder() {
        let rules = Rules {
            delete_rules: vec![delete("secret@example.test", None)],
            move_rules: vec![moved("secret@example.test", "secret")],
        };
        let message = message(1, Some("secret@example.test"), TimeDelta::zero());
        let shown = format!(
            "{rules:?} {:?} {:?} {message:?} {:?}",
            rules.delete_rules,
            rules.move_rules,
            to_folder(1, 0, "secret")
        );
        assert!(!shown.contains("secret"), "{shown}");
    }

    proptest! {
        #[test]
        fn a_pattern_without_wildcards_is_case_insensitive_equality(
            pattern in "[a-cA-C@.ąĄ]{0,6}",
            address in "[a-cA-C@.ąĄ]{0,6}",
        ) {
            let equal = pattern.to_lowercase() == address.to_lowercase();
            prop_assert_eq!(matches(&pattern, &address), equal);
            prop_assert!(matches(&pattern, &pattern.to_uppercase()));
        }

        #[test]
        fn a_star_matches_everything(address in "\\PC{0,40}") {
            prop_assert!(matches("*", &address));
        }

        #[test]
        fn stars_around_a_part_match_any_address_holding_it(
            before in "[a-z.]{0,8}",
            part in "[a-z@]{0,8}",
            after in "[a-z.]{0,8}",
        ) {
            let address = format!("{before}{part}{after}");
            let pattern = format!("*{part}*");
            prop_assert!(matches(&pattern, &address));
        }

        #[test]
        fn the_first_matching_rule_is_the_one_applied(
            hits in proptest::collection::vec(any::<bool>(), 0..8),
        ) {
            let rules = Rules {
                delete_rules: Vec::new(),
                move_rules: hits
                    .iter()
                    .map(|&hit| {
                        let from = if hit { "*@example.test" } else { "nobody@example.test" };
                        moved(from, "Foldery/Testy")
                    })
                    .collect(),
            };
            let messages = [message(1, Some("anna@example.test"), TimeDelta::zero())];
            let expected: Vec<Action> = hits
                .iter()
                .position(|&hit| hit)
                .map(|index| to_folder(1, index, "Foldery/Testy"))
                .into_iter()
                .collect();
            prop_assert_eq!(plan(&messages, &rules, now()), expected);
        }

        #[test]
        fn older_than_n_days_starts_right_after_n_days(
            days in 1u32..=3650,
            offset in -100_000i64..=100_000,
        ) {
            let rules = Rules {
                delete_rules: vec![delete("*", Some(days))],
                move_rules: Vec::new(),
            };
            let age = TimeDelta::days(i64::from(days)) + TimeDelta::seconds(offset);
            let messages = [message(1, Some("anna@example.test"), age)];
            prop_assert_eq!(!plan(&messages, &rules, now()).is_empty(), offset > 0);
        }
    }
}
