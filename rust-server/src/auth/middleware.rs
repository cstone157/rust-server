//! HTTP authentication middleware for protected Actix-web routes.
//!
//! Provides the `AuthMiddleware` struct (using the modern `Transform` trait),
//! plus an `auth_required` extractor that injects validated username into handlers.

use actix_web::dev::{forward_ready, Service, ServiceRequest, ServiceResponse, Error};
use actix_web::web::Data;
use actix_web::middleware::Transform;
use futures::future::LocalBoxFuture;
use jsonwebtoken::TokenData;

use super::jwt::JwtConfig;
use super::JwtClaims;

// ─── Key type for storing validated claims in request locals ───────────

/// Extension key used to store `JwtClaims` on `ServiceRequest`.
#[derive(Debug, Clone)]
pub struct AuthClaimsKey(pub Option<Data<TokenData<JwtClaims>>>);

impl Drop for AuthClaimsKey {
    fn drop(&mut self) {
        if let Some(claims) = self.0.take() {
            // Force-drop the Data reference before next middleware runs to avoid ordering issues
            std::mem::drop(claims);
        }
    }
}

// ─── Middleware struct ────────────────────────────────────────────────

/// Actix-web middleware that validates a Bearer JWT and stores claims on the request.
///
/// Routes scoped under this middleware will have `JwtClaims` injected into handlers
/// via the `auth_required` extractor. Public routes must be placed *outside* the
/// middleware scope.
pub struct AuthMiddleware;

impl Transform<ServiceRequest, ServiceResponse> for AuthMiddleware {
    type Error = Error;
    type InitError = ();
    type RequestTransform = AuthRequestTransform;
    type Future = std::pin::Pin<Box<dyn std::future::Future<Output = Result<Self::RequestTransform, Self::InitError>> + Send>>;

    fn new_transform(&self, req: ServiceRequest) -> Self::Future {
        let jwt_config = req.app_data::<Data<JwtConfig>>()
            .cloned()
            .expect("AuthMiddleware requires JwtConfig to be registered via app_data");

        Box::pin(std::future::ready(Ok(AuthRequestTransform { jwt_config })))
    }
}

/// Per-request middleware transform that validates the JWT.
struct AuthRequestTransform {
    jwt_config: Data<JwtConfig>,
}

impl Service<ServiceRequest> for AuthRequestTransform {
    type Response = ServiceResponse;
    type Error = Error;
    type Future = LocalBoxFuture<'static, std::result::Result<Self::Response, Self::Error>>;

    fn poll_ready(&self, cx: &mut std::task::Context<'_>) -> std::task::Poll<Result<(), Self::Error>> {
        forward_ready!(self)
    }

    fn call(&self, req: ServiceRequest, next: actix_web::dev::Next) -> Self::Future {
        let jwt_config = self.jwt_config.clone();

        Box::pin(async move {
            // Extract Authorization header
            let auth_header = match req.headers().get(actix_web::http::header::AUTHORIZATION) {
                Some(h) => h.to_str().map_err(|_| {
                    actix_web::error::ErrorUnauthorized(
                        serde_json::json!({
                            "error": "invalid_authorization_header",
                            "message": "Authorization header must be valid UTF-8"
                        })
                    )
                }),
                None => Err(actix_web::error::ErrorUnauthorized(
                    serde_json::json!({
                        "error": "missing_authorization",
                        "message": "Authorization header is required. Use: Bearer <token>"
                    })
                )),
            }?;

            // Parse "Bearer <token>"
            let token = auth_header.strip_prefix("Bearer ").ok_or_else(|| {
                actix_web::error::ErrorUnauthorized(
                    serde_json::json!({
                        "error": "invalid_authorization_format",
                        "message": "Authorization header must be in format: Bearer <token>"
                    })
                )
            })?;

            // Validate the JWT and extract claims
            let token_data = jwt_config.validate_access_token(token).map_err(|e| {
                match e {
                    super::JwtError::JsonWebToken(jwt_err) if jwt_err.kind().is_expired() => {
                        actix_web::error::ErrorUnauthorized(serde_json::json!({
                            "error": "token_expired",
                            "message": "Access token has expired. Use a refresh token to obtain a new one."
                        }))
                    }
                    _ => actix_web::error::ErrorUnauthorized(serde_json::json!({
                        "error": "invalid_token",
                        "message": "The provided access token is invalid."
                    }))
                }
            })?;

            // Store claims on the request for downstream handlers
            req.extensions_mut().insert(AuthClaimsKey(Some(Data::new(token_data))));

            // Continue to the next handler
            let res = next.call(req).await?;
            Ok(res)
        })
    }
}

// ─── Extractor ────────────────────────────────────────────────────────

/// Actix-web extractor that injects validated `JwtClaims` into handlers.
///
/// Requires `AuthMiddleware` to have run first (claims are stored on request locals).
/// When the middleware did not run or the token was invalid, this returns a 401 error.
pub struct AuthRequired(pub String);

impl actix_web::FromRequest for AuthRequired {
    type Error = Error;
    type Future = std::pin::Pin<Box<dyn std::future::Future<Output = Result<Self, Self::Error>>>>;

    fn from_request(req: &actix_web::HttpRequest, _bytes: &actix_web::web::Bytes) -> Self::Future {
        let auth_key = req.extensions().get::<AuthClaimsKey>();

        Box::pin(async move {
            match auth_key {
                Some(AuthClaimsKey(None)) | None => Err(actix_web::error::ErrorUnauthorized(
                    serde_json::json!({
                        "error": "unauthorized",
                        "message": "Authentication is required. Provide a valid Bearer token."
                    })
                )),
                Some(AuthClaimsKey(Some(data))) => {
                    let claims = data.as_ref();
                    if claims.claims.sub.is_empty() {
                        Err(actix_web::error::ErrorInternalServerError(
                            serde_json::json!({
                                "error": "malformed_claims",
                                "message": "Token claims are invalid."
                            })
                        ))
                    } else {
                        Ok(AuthRequired(claims.claims.sub.clone()))
                    }
                }
            }
        })
    }
}

// ─── Configuration ────────────────────────────────────────────────────

/// Extension trait for actix-web `web::ServiceConfig` to configure the
/// authentication middleware and apply it to a scope.
pub trait AuthConfig {
    /// Create a protected route scope with auth middleware applied.
    /// All routes under the returned scope require a valid JWT.
    fn auth_scope(&self, path: &str) -> actix_web::scope::Scope;
}

impl AuthConfig for actix_web::web::ServiceConfig {
    fn auth_scope<'a>(&'a self, path: &str) -> actix_web::scope::Scope {
        actix_web::web::scope(path)
            .wrap(AuthMiddleware::new())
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
            .service(
                web::scope("/protected")
                    .wrap(AuthMiddleware::new())
                    .service(
                        web::resource("/data").route(web::get().to(|| async { "secret" }))
                    )
            );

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
            .service(
                web::scope("/protected")
                    .wrap(AuthMiddleware::new())
                    .service(
                        web::resource("/data").route(web::get().to(
                            |auth: AuthRequired| async move { auth.0 }
                        ))
                    )
            );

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
        // Create a config with 0-hour expiry so the token is already expired
        let config = JwtConfig::new("test-secret-1234567890123456", 0, 1);
        let token = config.create_access_token("testuser").unwrap();

        let app = App::new()
            .app_data(web::Data::new(config))
            .service(
                web::scope("/protected")
                    .wrap(AuthMiddleware::new())
                    .service(
                        web::resource("/data").route(web::get().to(|| async { "secret" }))
                    )
            );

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
