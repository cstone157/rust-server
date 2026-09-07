//! HTTP authentication middleware for protected Actix-web routes.
//!
//! Provides the `auth_middleware` function (used via `from_fn`),
//! plus an `AuthConfig` extension trait for `.auth_scope()` and
//! an `auth_required` extractor that injects validated username into handlers.

use actix_web::middleware::{from_fn, Next};
use actix_web::{FromRequest, HttpRequest, HttpMessage};
use actix_web::web::Data;
use futures::future::LocalBoxFuture;
use jsonwebtoken::TokenData;

use super::jwt::JwtConfig;
use super::JwtClaims;

// -- Standalone auth middleware function (used with from_fn) --

/// Authentication middleware function for actix-web `from_fn`.
///
/// Validates Bearer tokens from the Authorization header and stores
/// validated claims in request extensions for downstream handlers.
pub async fn auth_middleware(
    req: HttpRequest,
    next: Next<actix_web::dev::Payload>,
) -> Result<actix_web::HttpResponse, actix_web::Error> {
    let jwt_config = req.app_data::<Data<JwtConfig>>()
        .cloned()
        .expect("auth_middleware requires JwtConfig to be registered via app_data");

    let auth_header = match req.headers().get(actix_web::http::header::AUTHORIZATION) {
        Some(h) => h.to_str().map_err(|_| {
            actix_web::error::ErrorUnauthorized(
                serde_json::json!({"error": "invalid_authorization_header", "message": "Authorization header must be valid UTF-8"})
            )
        }),
        None => Err(actix_web::error::ErrorUnauthorized(
            serde_json::json!({"error": "missing_authorization", "message": "Authorization header is required. Use: Bearer <token>"})
        )),
    }?;

    let token = auth_header.strip_prefix("Bearer ").ok_or_else(|| {
        actix_web::error::ErrorUnauthorized(
            serde_json::json!({"error": "invalid_authorization_format", "message": "Authorization header must be in format: Bearer <token>"})
        )
    })?;

    let token_data = jwt_config.validate_access_token(token).map_err(|e| {
        match e {
            super::JwtError::JsonWebToken(jwt_err) if matches!(jwt_err.kind(), jsonwebtoken::errors::ErrorKind::ExpiredSignature) => {
                actix_web::error::ErrorUnauthorized(serde_json::json!({"error": "token_expired", "message": "Access token has expired. Use a refresh token to obtain a new one."}))
            }
            _ => actix_web::error::ErrorUnauthorized(serde_json::json!({"error": "invalid_token", "message": "The provided access token is invalid."}))
        }
    })?;

    req.extensions_mut().insert(AuthClaimsKey(token_data));
    let res = next.call(req).await?;
    Ok(res)
}

// -- Key type for storing validated claims in request extensions --

/// Extension key used to store `JwtClaims` in request extensions.
#[derive(Debug, Clone)]
pub struct AuthClaimsKey(pub TokenData<JwtClaims>);

// -- Extractor --

/// Actix-web extractor that injects validated `JwtClaims` into handlers.
///
/// Requires AuthMiddleware to have run first (claims are stored on request locals).
pub struct AuthRequired(pub String);

impl FromRequest for AuthRequired {
    type Error = actix_web::Error;
    type Future = LocalBoxFuture<'static, Result<Self, Self::Error>>;

    fn from_request(req: &HttpRequest, _payload: &mut actix_web::dev::Payload) -> Self::Future {
        let auth_key = req.extensions().get::<AuthClaimsKey>().cloned();

        Box::pin(async move {
            match auth_key {
                Some(AuthClaimsKey(claims)) => {
                    if claims.claims.sub.is_empty() {
                        Err(actix_web::error::ErrorInternalServerError(
                            serde_json::json!({"error": "malformed_claims", "message": "Token claims are invalid."})
                        ))
                    } else {
                        Ok(AuthRequired(claims.claims.sub.clone()))
                    }
                }
                None => Err(actix_web::error::ErrorUnauthorized(
                    serde_json::json!({"error": "unauthorized", "message": "Authentication is required. Provide a valid Bearer token."})
                )),
            }
        })
    }
}

// -- Configuration --

/// Extension trait for actix-web `web::ServiceConfig` to configure the
/// authentication middleware and apply it to a scope.
pub trait AuthConfig {
    /// Create a protected route scope with auth middleware applied.
    fn auth_scope(&self, path: &str) -> actix_web::Scope;
}

impl AuthConfig for actix_web::web::ServiceConfig {
    fn auth_scope(&mut self, path: &str) -> actix_web::Scope {
        actix_web::web::scope(path)
            .wrap(from_fn(|req: HttpRequest, next: Next<actix_web::dev::Payload>| {
                let jwt_config = req.app_data::<Data<JwtConfig>>()
                    .cloned()
                    .expect("AuthMiddleware requires JwtConfig to be registered via app_data");

                Box::pin(async move {
                    let auth_header = match req.headers().get(actix_web::http::header::AUTHORIZATION) {
                        Some(h) => h.to_str().map_err(|_| {
                            actix_web::error::ErrorUnauthorized(
                                serde_json::json!({"error": "invalid_authorization_header", "message": "Authorization header must be valid UTF-8"})
                            )
                        }),
                        None => Err(actix_web::error::ErrorUnauthorized(
                            serde_json::json!({"error": "missing_authorization", "message": "Authorization header is required. Use: Bearer <token>"})
                        )),
                    }?;

                    let token = auth_header.strip_prefix("Bearer ").ok_or_else(|| {
                        actix_web::error::ErrorUnauthorized(
                            serde_json::json!({"error": "invalid_authorization_format", "message": "Authorization header must be in format: Bearer <token>"})
                        )
                    })?;

                    let token_data = jwt_config.validate_access_token(token).map_err(|e| {
                        match e {
                            super::JwtError::JsonWebToken(jwt_err) if matches!(jwt_err.kind(), jsonwebtoken::errors::ErrorKind::ExpiredSignature) => {
                                actix_web::error::ErrorUnauthorized(serde_json::json!({"error": "token_expired", "message": "Access token has expired. Use a refresh token to obtain a new one."}))
                            }
                            _ => actix_web::error::ErrorUnauthorized(serde_json::json!({"error": "invalid_token", "message": "The provided access token is invalid."}))
                        }
                    })?;

                    req.extensions_mut().insert(AuthClaimsKey(token_data));
                    let res = next.call(req).await?;
                    Ok(res)
                })
            }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use actix_web::{test, web, App};

    fn make_jwt_config() -> JwtConfig {
        JwtConfig::new("test-secret-1234567890123456", 1, 168)
    }

    #[actix_web::test]
    async fn test_unprotected_route_returns_ok() {
        let config = make_jwt_config();
        let app = App::new()
            .app_data(web::Data::new(config))
            .service(
                web::resource("/public").route(web::get().to(|| async { "public" }))
            );

        let req = test::TestRequest::get().uri("/public").to_request();
        let resp = test::call_service(&app, req).await;
        assert!(resp.status().is_success());
    }

    #[actix_web::test]
    async fn test_protected_route_rejects_missing_token() {
        let config = make_jwt_config();
        let app = App::new()
            .app_data(web::Data::new(config))
            .configure(|cfg| {
                cfg.auth_scope("/protected")
                    .service(
                        web::resource("/data").route(web::get().to(|| async { "secret" }))
                    );
            });

        let req = test::TestRequest::get().uri("/protected/data").to_request();
        let resp = test::call_service(&app, req).await;
        assert_eq!(resp.status(), actix_web::http::StatusCode::UNAUTHORIZED);
    }

    #[actix_web::test]
    async fn test_protected_route_accepts_valid_token() {
        let config = make_jwt_config();
        let token = config.create_access_token("testuser").unwrap();

        let app = App::new()
            .app_data(web::Data::new(config.clone()))
            .configure(|cfg| {
                cfg.auth_scope("/protected")
                    .service(
                        web::resource("/data").route(web::get().to(
                            |auth: AuthRequired| async move { auth.0 }
                        ))
                    );
            });

        let req = test::TestRequest::get()
            .uri("/protected/data")
            .append_header(("authorization", &format!("Bearer {}", token)))
            .to_request();
        let resp = test::call_service(&app, req).await;
        assert!(resp.status().is_success());

        let body: String = test::read_body(resp).await.into();
        assert_eq!(body, "testuser");
    }

    #[actix_web::test]
    async fn test_protected_route_rejects_expired_token() {
        let config = JwtConfig::new("test-secret-1234567890123456", 0, 1);
        let token = config.create_access_token("testuser").unwrap();

        let app = App::new()
            .app_data(web::Data::new(config))
            .configure(|cfg| {
                cfg.auth_scope("/protected")
                    .service(
                        web::resource("/data").route(web::get().to(|| async { "secret" }))
                    );
            });

        let req = test::TestRequest::get()
            .uri("/protected/data")
            .append_header(("authorization", &format!("Bearer {}", token)))
            .to_request();
        let resp = test::call_service(&app, req).await;
        assert_eq!(resp.status(), actix_web::http::StatusCode::UNAUTHORIZED);

        let body: serde_json::Value = test::read_body(resp).await.into();
        assert_eq!(body["error"], "token_expired");
    }

    #[actix_web::test]
    async fn test_auth_scope_convenience_method() {
        let config = make_jwt_config();
        let token = config.create_access_token("alice").unwrap();

        let app = App::new()
            .app_data(web::Data::new(config.clone()))
            .configure(|cfg| {
                cfg.auth_scope("/api/protected")
                    .service(
                        web::resource("/me").route(web::get().to(
                            |auth: AuthRequired| async move { auth.0 }
                        ))
                    );
            });

        let req = test::TestRequest::get()
            .uri("/api/protected/me")
            .append_header(("authorization", &format!("Bearer {}", token)))
            .to_request();
        let resp = test::call_service(&app, req).await;
        assert!(resp.status().is_success());
    }
}
