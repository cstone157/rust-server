/// Auth middleware for protected routes using JWT Bearer tokens
/// 
/// This module provides:
/// - `AuthUser` extractor that validates JWT tokens automatically  
/// - Example handlers demonstrating protected route patterns
/// - Integration with actix-web-httpauth for middleware-style authentication

use actix_web::{dev::Payload, HttpRequest, HttpResponse};
use std::future::ready;
use crate::auth::{Claims, validate_access_token};
use crate::error::AppError;

// ---------------------------------------------------------------------------
/// AuthUser — JWT claims extractor for protected handlers
/// ---------------------------------------------------------------------------

/// Wrapper around validated JWT claims, usable as a handler parameter.
#[derive(Debug, Clone)]
pub struct AuthUser(pub Claims);

impl actix_web::FromRequest for AuthUser {
    type Error = AppError;
    type Future = std::future::Ready<Result<Self, Self::Error>>;

    fn from_request(req: &HttpRequest, _payload: &mut Payload) -> Self::Future {
        let auth_header = match req.headers().get("Authorization") {
            Some(val) => match val.to_str() {
                Ok(s) => s.to_string(),
                Err(_) => return ready(Err(AppError::Auth("Invalid Authorization header encoding".into()))),
            },
            None => return ready(Err(AppError::Auth("Missing Authorization header".into()))),
        };

        if !auth_header.starts_with("Bearer ") {
            return ready(Err(AppError::Auth("Authorization must use Bearer scheme".into())));
        }

        let token = &auth_header[7..];
        match validate_access_token(token) {
            Ok(claims) => ready(Ok(AuthUser(claims))),
            Err(_) => ready(Err(AppError::Auth("Invalid or expired access token".into()))),
        }
    }
}

// ---------------------------------------------------------------------------
/// Example protected handlers demonstrating the AuthUser pattern
/// ---------------------------------------------------------------------------

/// Example handler that requires authentication via AuthUser extractor.
/// 
/// In production, replace this with actual logic for playback, media, etc.
pub async fn example_protected_handler(user: AuthUser) -> HttpResponse {
    HttpResponse::Ok().json(serde_json::json!({
        "message": "Access granted to protected resource",
        "user_id": user.0.sub,
        "username": user.0.username,
    }))
}

// ---------------------------------------------------------------------------
/// Tests
/// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use actix_web::{test, App, web, dev::Service};
    use crate::auth::jwt::{create_access_token, create_refresh_token};

    #[actix_web::test]
    async fn test_protected_handler_with_valid_token() {
        let token = create_access_token("user-123", "alice").unwrap();

        let app = test::init_service(
            App::new()
                .service(web::resource("/").route(web::get().to(example_protected_handler))),
        ).await;

        let req = test::TestRequest::get()
            .uri("/")
            .insert_header(("Authorization", format!("Bearer {}", token)))
            .to_request();

        let resp = app.call(req).await.unwrap();
        assert_eq!(resp.status(), actix_web::http::StatusCode::OK);

        let body: serde_json::Value = serde_json::from_slice(&actix_web::body::to_bytes(resp.into_body()).await.unwrap()).unwrap();
        assert_eq!(body["user_id"], "user-123");
        assert_eq!(body["username"], "alice");
    }

    #[actix_web::test]
    async fn test_protected_handler_without_token() {
        let app = test::init_service(
            App::new()
                .service(web::resource("/").route(web::get().to(example_protected_handler))),
        ).await;

        let req = test::TestRequest::get().uri("/").to_request();
        let resp = app.call(req).await.unwrap();
        assert_eq!(resp.status(), actix_web::http::StatusCode::UNAUTHORIZED);
    }

    #[actix_web::test]
    async fn test_protected_handler_with_refresh_token_rejected() {
        // Refresh tokens should be rejected by the AuthUser extractor (which validates access tokens)
        let refresh_token = create_refresh_token("user-789", "charlie").unwrap();

        let app = test::init_service(
            App::new()
                .service(web::resource("/").route(web::get().to(example_protected_handler))),
        ).await;

        let req = test::TestRequest::get()
            .uri("/")
            .insert_header(("Authorization", format!("Bearer {}", refresh_token)))
            .to_request();

        // Refresh tokens should be rejected since AuthUser expects access tokens
        let resp = app.call(req).await.unwrap();
        assert_eq!(resp.status(), actix_web::http::StatusCode::UNAUTHORIZED);
    }

    #[actix_web::test]
    async fn test_protected_handler_with_invalid_token() {
        let app = test::init_service(
            App::new()
                .service(web::resource("/").route(web::get().to(example_protected_handler))),
        ).await;

        let req = test::TestRequest::get()
            .uri("/")
            .insert_header(("Authorization", "Bearer invalid-token-here"))
            .to_request();

        let resp = app.call(req).await.unwrap();
        assert_eq!(resp.status(), actix_web::http::StatusCode::UNAUTHORIZED);
    }

    #[actix_web::test]
    async fn test_protected_handler_wrong_scheme() {
        let app = test::init_service(
            App::new()
                .service(web::resource("/").route(web::get().to(example_protected_handler))),
        ).await;

        // Using "Basic" instead of "Bearer"
        let req = test::TestRequest::get()
            .uri("/")
            .insert_header(("Authorization", "Basic dXNlcjpwYXNz"))
            .to_request();

        let resp = app.call(req).await.unwrap();
        assert_eq!(resp.status(), actix_web::http::StatusCode::UNAUTHORIZED);
    }
}
