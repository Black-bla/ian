use std::sync::Arc;

use axum::{
    Json, Router,
    extract::{Path, State},
    http::StatusCode,
    response::IntoResponse,
    routing::get,
};

use crate::db::products::ProductDb;

pub type SharedProductDb = Arc<ProductDb>;

pub fn router(db: SharedProductDb) -> Router {
    Router::new()
        .route("/", get(list_products).post(create_product))
        .route(
            "/{product_id}",
            get(get_product).put(update_product).delete(delete_product),
        )
        .with_state(db)
}

async fn list_products(
    State(db): State<SharedProductDb>,
) -> Result<Json<Vec<crate::models::product::Product>>, StatusCode> {
    db.all()
        .await
        .map(Json)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn get_product(
    State(db): State<SharedProductDb>,
    Path(product_id): Path<i32>,
) -> Result<Json<crate::models::product::Product>, StatusCode> {
    db.find_by_id(product_id)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
        .map(Json)
        .ok_or(StatusCode::NOT_FOUND)
}

async fn create_product(
    State(db): State<SharedProductDb>,
    Json(product): Json<crate::models::product::Product>,
) -> Result<impl IntoResponse, StatusCode> {
    db.create(product)
        .await
        .map(|product| (StatusCode::CREATED, Json(product)))
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

async fn update_product(
    State(db): State<SharedProductDb>,
    Path(product_id): Path<i32>,
    Json(product): Json<crate::models::product::Product>,
) -> Result<Json<crate::models::product::Product>, StatusCode> {
    db.update(product_id, product)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
        .map(Json)
        .ok_or(StatusCode::NOT_FOUND)
}

async fn delete_product(
    State(db): State<SharedProductDb>,
    Path(product_id): Path<i32>,
) -> Result<StatusCode, StatusCode> {
    match db
        .delete(product_id)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
    {
        true => Ok(StatusCode::NO_CONTENT),
        false => Err(StatusCode::NOT_FOUND),
    }
}
