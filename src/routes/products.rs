use std::sync::Arc;

use axum::{
    Json, Router,
    extract::{FromRef, Path, State},
    http::StatusCode,
    response::IntoResponse,
    routing::get,
};
use better_auth::BetterAuth;
use better_auth::integrations::axum::CurrentSession;
use better_auth::prelude::AuthUser;

use crate::auth_schema::AppAuthSchema;
use crate::db::products::ProductDb;
use crate::models::product::Product;

pub fn router<S>() -> Router<S>
where
    S: Clone + Send + Sync + 'static,
    Arc<ProductDb>: FromRef<S>,
    Arc<BetterAuth<AppAuthSchema>>: FromRef<S>,
{
    Router::new()
        .route("/", get(list_products).post(create_product))
        .route(
            "/{product_id}",
            get(get_product).put(update_product).delete(delete_product),
        )
}

async fn list_products(State(db): State<Arc<ProductDb>>) -> Result<Json<Vec<Product>>, StatusCode> {
    db.all()
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn get_product(
    State(db): State<Arc<ProductDb>>,
    Path(product_id): Path<i32>,
) -> Result<Json<Product>, StatusCode> {
    db.find_by_id(product_id)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
        .map(Json)
        .ok_or(StatusCode::NOT_FOUND)
}

async fn create_product(
    State(db): State<Arc<ProductDb>>,
    session: CurrentSession<AppAuthSchema>,
    Json(product): Json<Product>,
) -> Result<impl IntoResponse, StatusCode> {
    require_product_write_access(&session)?;
    db.create(product)
        .await
        .map(|product| (StatusCode::CREATED, Json(product)))
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn update_product(
    State(db): State<Arc<ProductDb>>,
    session: CurrentSession<AppAuthSchema>,
    Path(product_id): Path<i32>,
    Json(product): Json<Product>,
) -> Result<Json<Product>, StatusCode> {
    require_product_write_access(&session)?;
    db.update(product_id, product)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
        .map(Json)
        .ok_or(StatusCode::NOT_FOUND)
}

async fn delete_product(
    State(db): State<Arc<ProductDb>>,
    session: CurrentSession<AppAuthSchema>,
    Path(product_id): Path<i32>,
) -> Result<StatusCode, StatusCode> {
    require_product_write_access(&session)?;
    match db
        .delete(product_id)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
    {
        true => Ok(StatusCode::NO_CONTENT),
        false => Err(StatusCode::NOT_FOUND),
    }
}

fn require_product_write_access(session: &CurrentSession<AppAuthSchema>) -> Result<(), StatusCode> {
    let can_write = session.user.role().is_some_and(|roles| {
        roles
            .split(',')
            .map(str::trim)
            .any(|role| matches!(role, "admin" | "editor"))
    });

    can_write.then_some(()).ok_or(StatusCode::FORBIDDEN)
}
