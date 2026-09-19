use actix_web::{web, HttpResponse};
use serde::{Deserialize, Serialize};

use crate::auth::middleware::AuthUser;
use crate::error::AppError;
use crate::media::{MediaDatabase, MediaItem};

// ---------------------------------------------------------------------------
// Request / response types
// ---------------------------------------------------------------------------

/// Query parameters for the list endpoint
#[derive(Deserialize)]
pub struct ListQuery {
    #[serde(default = "default_limit")]
    pub limit: i64,
    #[serde(default)]
    pub offset: i64,
    #[serde(default)]
    pub format: Option<String>,
}

fn default_limit() -> i64 {
    20
}

/// Paginated response envelope for media lists
#[derive(Serialize)]
pub struct MediaListResponse {
    pub items: Vec<MediaItemSummary>,
    pub total: i64,
    pub limit: i64,
    pub offset: i64,
}

/// Lightweight summary returned in list responses (avoids exposing full metadata)
#[derive(Serialize)]
pub struct MediaItemSummary {
    pub id: String,
    pub title: String,
    pub file_path: String,
    pub format: String,
    pub duration_secs: Option<i64>,
    pub album: Option<String>,
    pub artist: Option<String>,
}

impl From<&MediaItem> for MediaItemSummary {
    fn from(item: &MediaItem) -> Self {
        Self {
            id: item.id.to_string(),
            title: item.title.clone(),
            file_path: item.file_path.clone(),
            format: item.format.clone(),
            duration_secs: item.duration_secs,
            album: item.album.clone(),
            artist: item.artist.clone(),
        }
    }
}

/// Query parameters for the search endpoint
#[derive(Deserialize)]
pub struct SearchQuery {
    pub q: String,
    #[serde(default = "default_limit")]
    pub limit: i64,
}

// ---------------------------------------------------------------------------
// Route registration
// ---------------------------------------------------------------------------

/// Register media routes.
pub fn init(config: &mut web::ServiceConfig) {
    config.service(
        web::scope("/media")
            .route("", web::get().to(list_media))
            .route("/search", web::get().to(search_media))
            .route("/{id}", web::get().to(get_media_info)),
    );
}

/// Deprecated: use init() instead.
pub fn register_services(config: &mut web::ServiceConfig) {
    init(config);
}

// ---------------------------------------------------------------------------
// Handlers
// ---------------------------------------------------------------------------

/// List media items with optional pagination and format filter.
/// GET /api/media?limit=20&offset=0&format=mp3
pub async fn list_media(
    db: web::Data<MediaDatabase>,
    query: web::Query<ListQuery>,
) -> Result<HttpResponse, AppError> {
    let limit = query.limit.clamp(1, 500);
    let offset = query.offset.max(0);

    let total = if let Some(ref fmt) = query.format {
        db.count_media_items(Some(fmt.as_str()))
            .map_err(|e| AppError::Media(e.to_string()))?
    } else {
        db.count_media_items(None)
            .map_err(|e| AppError::Media(e.to_string()))?
    };

    let items = db
        .list_media_items(limit, offset, query.format.as_deref())
        .map_err(|e| AppError::Media(e.to_string()))?;

    let summaries: Vec<MediaItemSummary> = items.iter().map(MediaItemSummary::from).collect();

    Ok(HttpResponse::Ok().json(MediaListResponse {
        items: summaries,
        total,
        limit,
        offset,
    }))
}

/// Search media items by title, album, or artist (case-insensitive partial match).
/// GET /api/media/search?q=bohemian&limit=10
pub async fn search_media(
    _user: AuthUser,
    db: web::Data<MediaDatabase>,
    query: web::Query<SearchQuery>,
) -> Result<HttpResponse, AppError> {
    let limit = query.limit.clamp(1, 200);
    let results = db
        .search_media_items(&query.q, limit)
        .map_err(|e| AppError::Media(e.to_string()))?;

    let summaries: Vec<MediaItemSummary> = results.iter().map(MediaItemSummary::from).collect();

    Ok(HttpResponse::Ok().json(serde_json::json!({
        "query": query.q,
        "total": summaries.len(),
        "items": summaries,
    })))
}

/// Get full metadata for a single media item by ID.
/// GET /api/media/{id}
pub async fn get_media_info(
    _user: AuthUser,
    db: web::Data<MediaDatabase>,
    path: web::Path<String>,
) -> Result<HttpResponse, AppError> {
    let id = path.into_inner();

    // Attempt to parse as UUID for stricter validation
    if uuid::Uuid::parse_str(&id).is_err() {
        return Err(AppError::BadRequest("Invalid media item ID".into()));
    }

    let item = db
        .find_media_item(&id)
        .map_err(|e| AppError::Media(e.to_string()))?;

    match item {
        Some(media) => Ok(HttpResponse::Ok().json(media)),
        None => Err(AppError::NotFound(format!("Media item '{}' not found", id))),
    }
}
