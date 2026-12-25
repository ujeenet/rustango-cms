//! `POST /api/v2/auth/login` — a member session a browser SPA can hold.
//!
//! Member auth was cookie-only: `rustango_member_session` is
//! `HttpOnly; SameSite=Lax`, and Lax cookies are simply not sent on
//! cross-site fetches. So a decoupled frontend on its own origin could
//! not authenticate a member *at all* — CORS and `credentials:
//! "include"` do not help, because the browser never attaches the
//! cookie. Gated content was unreachable except from a same-origin page.
//!
//! The token here is deliberately **not a new credential format**: it is
//! the exact same signed value the cookie carries, minted by
//! `member_auth::encode` and verified by `member_auth::decode`. So it
//! inherits the existing expiry, the tenant binding, and the rule that a
//! password change invalidates outstanding sessions — and it cannot
//! drift from the cookie path, because there is only one path.
//!
//! What changes is transport: the SPA holds the value and sends
//! `Authorization: Bearer <token>` instead of relying on a cookie the
//! browser refuses to send.

use axum::extract::FromRequestParts;
use axum::http::request::Parts;
use axum::response::{IntoResponse, Response};
use axum::Json;
use rustango::tenancy::extractors::TenantScope;
use rustango::tenancy::auth::User;
use rustango::tenancy::member_auth;
use serde::Deserialize;
use std::convert::Infallible;

/// Where credentials are posted.
pub const LOGIN_PATH: &str = "/api/v2/auth/login";

/// Credentials. Accepts JSON or form encoding, so a SPA and an HTML form
/// can both post here.
#[derive(Deserialize)]
pub struct LoginForm {
    /// Email or username — whatever the member signed up with.
    pub identifier: String,
    pub password: String,
}

/// `POST /api/v2/auth/login`
///
/// Accepts `application/json` or form encoding, decided by
/// `Content-Type`, so a SPA and a plain HTML form can both post here.
/// Two separate handlers would need two routes for one path.
pub async fn login(
    tenant: TenantScope,
    ctx: crate::tenant_keys::TenantKeys,
    request: crate::security_log::LoginRequest,
    headers: axum::http::HeaderMap,
    body: axum::body::Bytes,
) -> Response {
    let is_json = headers
        .get(axum::http::header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|v| v.starts_with("application/json"));

    let parsed: Result<LoginForm, String> = if is_json {
        serde_json::from_slice(&body).map_err(|e| e.to_string())
    } else {
        serde_urlencoded::from_bytes(&body).map_err(|e| e.to_string())
    };
    let Ok(form) = parsed else {
        return crate::api::error::ApiError::bad_request(
            "expected `identifier` and `password`, as JSON or form encoding",
        )
        .into_response();
    };

    login_inner(&tenant, &ctx, &request, &form).await
}

async fn login_inner(
    tenant: &TenantScope,
    ctx: &crate::tenant_keys::TenantKeys,
    request: &crate::security_log::LoginRequest,
    form: &LoginForm,
) -> Response {
    use crate::admin::MemberLoginError;
    use crate::api::error::{ApiError, ErrorCode};
    let Some(tenant_slug) = rustango::core::tenant::TenantSlug::of(&tenant.org) else {
        return ApiError::new(ErrorCode::Internal, "tenant has no id").into_response();
    };
    let outcome = crate::admin::authenticate_member(
        tenant.pool(),
        &tenant_slug,
        request,
        "api",
        &form.identifier,
        &form.password,
    )
    .await;
    let user = match outcome {
        Ok(user) => user,
        // One message for "no such account" and "wrong password" — the
        // difference is an account-enumeration oracle, and a client can
        // do nothing useful with it either way.
        Err(MemberLoginError::Invalid) => {
            return ApiError::new(ErrorCode::Unauthenticated, "invalid credentials")
                .into_response();
        }
        Err(MemberLoginError::Refused(refused)) => return refused_response(refused),
    };

    let uid = user.id.get().copied().unwrap_or_default();
    let ttl = crate::admin::members::MEMBER_SESSION_TTL;
    let mut payload = member_auth::MemberSessionPayload::new(
        uid,
        &tenant_slug,
        ttl,
        rustango::auth::signed_cookie::PasswordFingerprint::of(&ctx.session_secret, &user.password_hash),
    );
    // After the last revocation, or a login in that same second is refused.
    if let Some(revoked) = user.sessions_revoked_at {
        payload.iat = payload.iat.max(revoked.timestamp() + 1);
    }
    let token = member_auth::encode(&ctx.session_secret, &payload);

    Json(serde_json::json!({
        "token": token,
        "token_type": "Bearer",
        "expires_in": ttl,
        "member": {
            "id": uid,
            "username": user.username,
            "email": user.email,
        },
    }))
    .into_response()
}

/// A login the throttle refused, in the API's error envelope, with the
/// framework's `Retry-After`.
fn refused_response(refused: rustango::auth::login_throttle::LoginRefused) -> Response {
    use crate::api::error::{ApiError, ErrorCode};
    use rustango::auth::login_throttle::LoginRefused;
    let (error, retry_after) = match refused {
        LoginRefused::Throttled { retry_after_secs } => (
            ApiError::new(ErrorCode::RateLimited, "too many login attempts"),
            retry_after_secs,
        ),
        // `Busy`, and any refusal a later release adds.
        _ => (
            ApiError::new(ErrorCode::Unavailable, "login is busy, try again"),
            1,
        ),
    };
    let mut resp = error.into_response();
    resp.headers_mut()
        .insert(axum::http::header::RETRY_AFTER, retry_after.into());
    resp
}

/// A member resolved from `Authorization: Bearer <token>`.
///
/// Never rejects — like [`member_auth::CurrentMember`] and
/// `SessionUser`, an absent or invalid token simply means "anonymous",
/// because these endpoints serve anonymous callers by design. A bad
/// token must not turn a public page into a 401.
#[derive(Debug, Clone)]
pub struct BearerMember(pub Option<User>);

impl<S: Send + Sync> FromRequestParts<S> for BearerMember {
    type Rejection = Infallible;

    async fn from_request_parts(parts: &mut Parts, _state: &S) -> Result<Self, Self::Rejection> {
        let Some(token) = bearer_token(parts) else {
            return Ok(Self(None));
        };
        let Some(keys) = crate::tenant_keys::TenantKeys::of(parts) else {
            return Ok(Self(None));
        };
        let Ok(scope) = rustango::tenancy::extractors::TenantScope::from_request_parts(parts, &()).await else {
            return Ok(Self(None));
        };
        // Same verification the cookie path runs: signature, expiry, and
        // the tenant the token was minted for.
        let Some(tenant) = rustango::core::tenant::TenantSlug::of(&scope.org) else {
            return Ok(Self(None));
        };
        let Ok(payload) = member_auth::decode(&keys.session_secret, &tenant, &token) else {
            return Ok(Self(None));
        };
        let pool = scope.pool();

        use rustango::core::Column as _;
        use rustango::sql::FetcherPool as _;
        let user = User::objects()
            .where_(User::id.eq(payload.uid))
            .fetch(pool)
            .await
            .unwrap_or_default()
            .into_iter()
            .next()
            .filter(|u| u.active)
            // The cookie's rule: a password change, a sign-out everywhere
            // or a deactivation ends every session, SPA ones included.
            .filter(|u| {
                payload.pwf.matches(&keys.session_secret, &u.password_hash)
                    && u.password_changed_at.is_none_or(|t| payload.iat >= t.timestamp())
                    && u.sessions_revoked_at.is_none_or(|t| payload.iat > t.timestamp())
            });
        Ok(Self(user))
    }
}

/// Pull the token out of an `Authorization: Bearer …` header.
fn bearer_token(parts: &Parts) -> Option<String> {
    let raw = parts
        .headers
        .get(axum::http::header::AUTHORIZATION)?
        .to_str()
        .ok()?;
    let (scheme, value) = raw.split_once(' ')?;
    scheme
        .eq_ignore_ascii_case("bearer")
        .then(|| value.trim().to_owned())
        .filter(|v| !v.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parts_with(header: Option<&str>) -> Parts {
        let mut b = axum::http::Request::builder().uri("/");
        if let Some(h) = header {
            b = b.header(axum::http::header::AUTHORIZATION, h);
        }
        b.body(()).unwrap().into_parts().0
    }

    #[test]
    fn extracts_a_bearer_token() {
        assert_eq!(
            bearer_token(&parts_with(Some("Bearer abc.def"))),
            Some("abc.def".to_owned()),
        );
    }

    #[test]
    fn the_scheme_is_case_insensitive() {
        // RFC 9110 says the scheme is case-insensitive, and clients vary.
        for h in ["bearer abc", "BEARER abc", "BeArEr abc"] {
            assert_eq!(bearer_token(&parts_with(Some(h))), Some("abc".to_owned()));
        }
    }

    #[test]
    fn another_scheme_is_not_a_bearer_token() {
        assert_eq!(bearer_token(&parts_with(Some("Basic abc"))), None);
    }

    #[test]
    fn a_missing_or_empty_header_yields_nothing() {
        assert_eq!(bearer_token(&parts_with(None)), None);
        assert_eq!(bearer_token(&parts_with(Some("Bearer"))), None);
        assert_eq!(bearer_token(&parts_with(Some("Bearer   "))), None);
    }
}
