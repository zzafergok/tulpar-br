use fake::Fake as _;
use fake::faker::internet::en::SafeEmail;
use fake::faker::name::en::Name;
use secrecy::SecretString;
use tulpar_domain::common::display_name::DisplayName;
use tulpar_domain::common::email::Email;
use tulpar_domain::common::ids::UserId;
use tulpar_domain::user::entity::{NewUser, Role};

#[must_use]
pub fn fake_new_user(role: Role) -> NewUser {
    let email_str: String = SafeEmail().fake();
    let name_str: String = Name().fake();
    let trimmed: String = name_str.chars().take(32).collect();
    NewUser {
        id: UserId::new(),
        email: Email::parse(email_str).unwrap(),
        password_hash: String::from("test-hash:Password123!"),
        display_name: DisplayName::parse(trimmed)
            .unwrap_or_else(|_| DisplayName::parse("Tulpar User").unwrap()),
        role,
    }
}

#[must_use]
pub fn default_password() -> SecretString {
    SecretString::from("Password123!")
}
