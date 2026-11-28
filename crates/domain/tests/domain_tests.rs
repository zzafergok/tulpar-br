#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use proptest::prelude::*;
use time::{Duration, OffsetDateTime};
use tulpar_domain::auth::session::Session;
use tulpar_domain::common::display_name::DisplayName;
use tulpar_domain::common::email::Email;
use tulpar_domain::common::ids::{SessionFamilyId, SessionId, UserId};
use tulpar_domain::common::pagination::Cursor;
use tulpar_domain::common::password::RawPassword;
use tulpar_domain::user::entity::Role;

#[test]
fn email_normalizes_and_rejects_invalid() {
    let email = Email::parse("  Zafer.Demo@Tulpar.DEV ").unwrap();
    assert_eq!(email.as_str(), "zafer.demo@tulpar.dev");

    assert!(Email::parse("").is_err());
    assert!(Email::parse("missing-at.com").is_err());
    assert!(Email::parse("user@.bad.com").is_err());
    assert!(Email::parse("user name@tulpar.dev").is_err());
}

#[test]
fn password_bounds_and_debug_redaction() {
    assert!(RawPassword::parse("short").is_err());
    let valid = RawPassword::parse("Password123!").unwrap();
    assert_eq!(format!("{valid:?}"), "RawPassword([REDACTED])");
}

#[test]
fn display_name_trims_and_enforces_length() {
    assert!(DisplayName::parse(" ").is_err());
    assert!(DisplayName::parse("A").is_err());
    let dn = DisplayName::parse("  Tulpar User  ").unwrap();
    assert_eq!(dn.as_str(), "Tulpar User");
}

#[test]
fn session_active_respects_expiry_and_revocation() {
    let now = OffsetDateTime::now_utc();
    let active = Session {
        id: SessionId::new(),
        user_id: UserId::new(),
        family_id: SessionFamilyId::new(),
        refresh_token_hash: String::from("abc"),
        user_agent: None,
        expires_at: now + Duration::minutes(10),
        revoked_at: None,
        created_at: now,
    };
    assert!(active.is_active(now));

    let revoked = Session {
        revoked_at: Some(now),
        ..active.clone()
    };
    assert!(!revoked.is_active(now));

    let expired = Session {
        expires_at: now - Duration::seconds(1),
        ..active
    };
    assert!(!expired.is_active(now));
}

#[test]
fn role_and_cursor_clamp_behave_correctly() {
    assert_eq!(Role::try_from("admin").unwrap(), Role::Admin);
    assert!(Role::try_from("superuser").is_err());

    assert_eq!(Cursor::clamped(None, 0).limit, 1);
    assert_eq!(Cursor::clamped(None, 500).limit, 100);
}

proptest! {
    #[test]
    fn valid_generated_emails_parse_cleanly(
        local in "[a-z0-9]{1,12}",
        domain in "[a-z0-9]{2,10}",
        tld in "[a-z]{2,5}"
    ) {
        let raw = format!(" {local}@{domain}.{tld} ");
        let parsed = Email::parse(&raw);
        prop_assert!(parsed.is_ok());
    }
}
