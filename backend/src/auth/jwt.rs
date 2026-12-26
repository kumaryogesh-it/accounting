use chrono::Utc;
use jsonwebtoken::{decode, encode, DecodingKey, EncodingKey, Header, Validation};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::common::error::AppError;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JwtClaims {
    pub sub: Uuid,
    pub tenant_id: Uuid,
    pub email: String,
    pub is_super_admin: bool,
    pub iat: i64,
    pub exp: i64,
}

pub fn encode_access_token(
    secret: &str,
    ttl_seconds: i64,
    user_id: Uuid,
    tenant_id: Uuid,
    email: &str,
    is_super_admin: bool,
) -> Result<String, AppError> {
    let now = Utc::now().timestamp();
    let claims = JwtClaims {
        sub: user_id,
        tenant_id,
        email: email.to_string(),
        is_super_admin,
        iat: now,
        exp: now + ttl_seconds,
    };

    encode(
        &Header::default(),
        &claims,
        &EncodingKey::from_secret(secret.as_bytes()),
    )
    .map_err(|e| AppError::Internal(format!("JWT encoding failed: {}", e)))
}

pub fn decode_access_token(secret: &str, token: &str) -> Result<JwtClaims, AppError> {
    let validation = Validation::default();
    decode::<JwtClaims>(
        token,
        &DecodingKey::from_secret(secret.as_bytes()),
        &validation,
    )
    .map(|data| data.claims)
    .map_err(|e| AppError::Unauthorized(format!("Invalid or expired access token: {}", e)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn jwt_encode_and_decode_roundtrip() {
        let user_id = Uuid::new_v4();
        let tenant_id = Uuid::new_v4();
        let secret = "test-secret-key-minimum-length-32";
        let token = encode_access_token(secret, 900, user_id, tenant_id, "user@example.com", false)
            .expect("encode should succeed");
        let claims = decode_access_token(secret, &token).expect("decode should succeed");
        assert_eq!(claims.sub, user_id);
        assert_eq!(claims.tenant_id, tenant_id);
        assert_eq!(claims.email, "user@example.com");
        assert!(!claims.is_super_admin);
    }

    #[test]
    fn jwt_expired_token_is_rejected() {
        let secret = "test-secret-key-minimum-length-32";
        let token = encode_access_token(
            secret,
            -120,
            Uuid::new_v4(),
            Uuid::new_v4(),
            "a@b.com",
            false,
        )
        .expect("encode should succeed");
        let err = decode_access_token(secret, &token).unwrap_err();
        assert!(matches!(err, AppError::Unauthorized(_)));
    }

    #[test]
    fn jwt_wrong_secret_and_malformed_tokens_are_rejected() {
        let token = encode_access_token(
            "secret-one-32-chars-minimum-length",
            900,
            Uuid::new_v4(),
            Uuid::new_v4(),
            "a@b.com",
            true,
        )
        .unwrap();
        assert!(matches!(
            decode_access_token("secret-two-32-chars-minimum-length", &token),
            Err(AppError::Unauthorized(_))
        ));
        assert!(matches!(
            decode_access_token("secret-one-32-chars-minimum-length", "not.a.jwt"),
            Err(AppError::Unauthorized(_))
        ));
    }
}
