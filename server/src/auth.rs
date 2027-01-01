//! Device tokens and who is calling.

use axum::{
    extract::{FromRef, FromRequestParts, State},
    http::request::Parts,
};
use chrono::{Duration, Utc};
use jsonwebtoken::{DecodingKey, EncodingKey, Header, Validation, decode, encode};
use serde::{Deserialize, Serialize};
use crate::ids::new_opaque_token;

use crate::state::AppState;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeviceClaims {
    pub sub: String,
    pub exp: i64,
    pub iat: i64,
    pub jti: String,
}

#[derive(Debug, Clone)]
pub struct AuthPrincipal {
    pub principal_id: String,
}

pub fn issue_device_token(state: &AppState, principal_id: &str) -> anyhow::Result<String> {
    let now = Utc::now();
    let claims = DeviceClaims {
        sub: principal_id.to_string(),
        iat: now.timestamp(),
        exp: (now + Duration::days(90)).timestamp(),
        jti: new_opaque_token().to_string(),
    };
    let token = encode(
        &Header::default(),
        &claims,
        &EncodingKey::from_secret(state.config.jwt_secret.as_bytes()),
    )?;
    Ok(token)
}

pub fn verify_device_token(state: &AppState, token: &str) -> anyhow::Result<DeviceClaims> {
    let data = decode::<DeviceClaims>(
        token,
        &DecodingKey::from_secret(state.config.jwt_secret.as_bytes()),
        &Validation::default(),
    )?;
    Ok(data.claims)
}

impl<S> FromRequestParts<S> for AuthPrincipal
where
    AppState: FromRef<S>,
    S: Send + Sync,
{
    type Rejection = axum::http::StatusCode;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        let app_state = AppState::from_ref(state);
        let auth_header = parts
            .headers
            .get(axum::http::header::AUTHORIZATION)
            .and_then(|v| v.to_str().ok())
            .ok_or(axum::http::StatusCode::UNAUTHORIZED)?;

        let token = auth_header
            .strip_prefix("Bearer ")
            .ok_or(axum::http::StatusCode::UNAUTHORIZED)?;

        let claims = verify_device_token(&app_state, token)
            .map_err(|_| axum::http::StatusCode::UNAUTHORIZED)?;

        Ok(AuthPrincipal {
            principal_id: claims.sub,
        })
    }
}

/// Allows optional auth routes to use State without importing unused types.
#[allow(dead_code)]
pub type Authenticated<S> = State<S>;