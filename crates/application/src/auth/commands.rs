use secrecy::SecretString;

#[derive(Debug, Clone)]
pub struct RegisterCmd {
    pub email: String,
    pub password: SecretString,
    pub display_name: String,
    pub user_agent: Option<String>,
}

#[derive(Debug, Clone)]
pub struct LoginCmd {
    pub email: String,
    pub password: SecretString,
    pub user_agent: Option<String>,
}

#[derive(Debug, Clone)]
pub struct RefreshCmd {
    pub refresh_token: String,
    pub user_agent: Option<String>,
}

#[derive(Debug, Clone)]
pub struct ResetPasswordCmd {
    pub token: String,
    pub new_password: SecretString,
}
