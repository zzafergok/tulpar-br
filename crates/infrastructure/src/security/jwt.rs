use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use jsonwebtoken::{Algorithm, DecodingKey, EncodingKey, Header, Validation, decode, encode};
use rand::Rng as _;
use secrecy::ExposeSecret as _;
use serde::{Deserialize, Serialize};
use sha2::{Digest as _, Sha256};
use subtle::ConstantTimeEq as _;
use time::OffsetDateTime;
use tulpar_application::error::PortError;
use tulpar_application::ports::token_service::{AccessClaims, OneTimePurpose, TokenService};
use tulpar_domain::common::ids::UserId;
use tulpar_domain::user::entity::Role;
use tulpar_shared::config::JwtSettings;

#[derive(Debug, Clone)]
pub struct JwtTokenService {
    access_encoding: EncodingKey,
    access_decoding: DecodingKey,
    one_time_encoding: EncodingKey,
    one_time_decoding: DecodingKey,
    access_ttl_secs: u64,
    issuer: String,
}

#[derive(Debug, Serialize, Deserialize)]
struct OneTimeClaims {
    sub: UserId,
    purpose: OneTimePurpose,
    exp: i64,
    iss: String,
}

impl JwtTokenService {
    pub fn try_new(settings: &JwtSettings) -> Result<Self, PortError> {
        let access_secret = settings.access_secret.expose_secret().as_bytes();
        let refresh_secret = settings.refresh_secret.expose_secret().as_bytes();
        Ok(Self {
            access_encoding: EncodingKey::from_secret(access_secret)
                .map_err(|e| PortError::Token(e.to_string()))?,
            access_decoding: DecodingKey::from_secret(access_secret)
                .map_err(|e| PortError::Token(e.to_string()))?,
            one_time_encoding: EncodingKey::from_secret(refresh_secret)
                .map_err(|e| PortError::Token(e.to_string()))?,
            one_time_decoding: DecodingKey::from_secret(refresh_secret)
                .map_err(|e| PortError::Token(e.to_string()))?,
            access_ttl_secs: settings.access_ttl_secs,
            issuer: settings.issuer.clone(),
        })
    }
}

impl TokenService for JwtTokenService {
    fn issue_access_token(&self, user_id: UserId, role: Role) -> Result<(String, u64), PortError> {
        let now = OffsetDateTime::now_utc().unix_timestamp();
        let ttl_i64 = i64::try_from(self.access_ttl_secs).unwrap_or(900);
        let claims = AccessClaims {
            sub: user_id,
            role,
            iat: now,
            exp: now + ttl_i64,
            iss: self.issuer.clone(),
        };

        let token = encode(
            &Header::new(Algorithm::HS256),
            &claims,
            &self.access_encoding,
        )
        .map_err(|e| PortError::Token(e.to_string()))?;

        Ok((token, self.access_ttl_secs))
    }

    fn verify_access_token(&self, token: &str) -> Result<AccessClaims, PortError> {
        let mut validation = Validation::new(Algorithm::HS256);
        validation.set_issuer(&[self.issuer.as_str()]);
        let data = decode::<AccessClaims>(token, &self.access_decoding, &validation)
            .map_err(|e| PortError::Token(e.to_string()))?;
        Ok(data.claims)
    }

    fn issue_one_time_token(
        &self,
        user_id: UserId,
        purpose: OneTimePurpose,
    ) -> Result<String, PortError> {
        let now = OffsetDateTime::now_utc().unix_timestamp();
        let claims = OneTimeClaims {
            sub: user_id,
            purpose,
            exp: now + 3600,
            iss: self.issuer.clone(),
        };
        encode(
            &Header::new(Algorithm::HS256),
            &claims,
            &self.one_time_encoding,
        )
        .map_err(|e| PortError::Token(e.to_string()))
    }

    fn verify_one_time_token(
        &self,
        token: &str,
        expected_purpose: OneTimePurpose,
    ) -> Result<UserId, PortError> {
        let mut validation = Validation::new(Algorithm::HS256);
        validation.set_issuer(&[self.issuer.as_str()]);
        let data = decode::<OneTimeClaims>(token, &self.one_time_decoding, &validation)
            .map_err(|e| PortError::Token(e.to_string()))?;
        if data.claims.purpose != expected_purpose {
            return Err(PortError::Token(String::from("unexpected token purpose")));
        }
        Ok(data.claims.sub)
    }

    fn generate_refresh_token(&self) -> String {
        let mut bytes = [0_u8; 32];
        rand::rng().fill_bytes(&mut bytes);
        URL_SAFE_NO_PAD.encode(bytes)
    }

    fn hash_refresh_token(&self, token: &str) -> String {
        let digest = Sha256::digest(token.as_bytes());
        hex::encode(digest)
    }

    fn constant_time_eq(&self, a: &str, b: &str) -> bool {
        a.as_bytes().ct_eq(b.as_bytes()).into()
    }
}
