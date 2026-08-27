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
use tracing::{debug, error, info, warn};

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
    debug!("listing products");
    match db.all().await {
        Ok(products) => {
            info!(count = products.len(), "products listed");
            Ok(Json(products))
        }
        Err(error) => {
            error!(error = %error, "failed to list products");
            Err(StatusCode::INTERNAL_SERVER_ERROR)
        }
    }
}

async fn get_product(
    State(db): State<Arc<ProductDb>>,
    Path(product_id): Path<i32>,
) -> Result<Json<Product>, StatusCode> {
    debug!(%product_id, "loading product");
    match db.find_by_id(product_id).await {
        Ok(Some(product)) => {
            info!(%product_id, "product loaded");
            Ok(Json(product))
        }
        Ok(None) => {
            warn!(%product_id, "product not found");
            Err(StatusCode::NOT_FOUND)
        }
        Err(error) => {
            error!(%product_id, error = %error, "failed to load product");
            Err(StatusCode::INTERNAL_SERVER_ERROR)
        }
    }
}

async fn create_product(
    State(db): State<Arc<ProductDb>>,
    session: CurrentSession<AppAuthSchema>,
    Json(product): Json<Product>,
) -> Result<impl IntoResponse, StatusCode> {
    require_product_write_access(&session)?;
    info!(sku = %product.sku, "creating product");
    match db.create(product).await {
        Ok(product) => {
            info!(product_id = product.product_id, sku = %product.sku, "product created");
            Ok((StatusCode::CREATED, Json(product)))
        }
        Err(error) => {
            error!(error = %error, "failed to create product");
            Err(StatusCode::INTERNAL_SERVER_ERROR)
        }
    }
}

async fn update_product(
    State(db): State<Arc<ProductDb>>,
    session: CurrentSession<AppAuthSchema>,
    Path(product_id): Path<i32>,
    Json(product): Json<Product>,
) -> Result<Json<Product>, StatusCode> {
    require_product_write_access(&session)?;
    info!(%product_id, sku = %product.sku, "updating product");
    match db.update(product_id, product).await {
        Ok(Some(product)) => {
            info!(%product_id, sku = %product.sku, "product updated");
            Ok(Json(product))
        }
        Ok(None) => {
            warn!(%product_id, "cannot update missing product");
            Err(StatusCode::NOT_FOUND)
        }
        Err(error) => {
            error!(%product_id, error = %error, "failed to update product");
            Err(StatusCode::INTERNAL_SERVER_ERROR)
        }
    }
}

async fn delete_product(
    State(db): State<Arc<ProductDb>>,
    session: CurrentSession<AppAuthSchema>,
    Path(product_id): Path<i32>,
) -> Result<StatusCode, StatusCode> {
    require_product_write_access(&session)?;
    info!(%product_id, "deleting product");
    match db.delete(product_id).await {
        Ok(true) => {
            info!(%product_id, "product deleted");
            Ok(StatusCode::NO_CONTENT)
        }
        Ok(false) => {
            warn!(%product_id, "cannot delete missing product");
            Err(StatusCode::NOT_FOUND)
        }
        Err(error) => {
            error!(%product_id, error = %error, "failed to delete product");
            Err(StatusCode::INTERNAL_SERVER_ERROR)
        }
    }
}

fn require_product_write_access(session: &CurrentSession<AppAuthSchema>) -> Result<(), StatusCode> {
    let role = session.user.role().unwrap_or("viewer");
    let can_write = role
        .split(',')
        .map(str::trim)
        .any(|role| matches!(role, "admin" | "editor"));

    if can_write {
        debug!(user_id = %session.user.id(), role, "product mutation authorized");
        Ok(())
    } else {
        warn!(user_id = %session.user.id(), role, "product mutation denied");
        Err(StatusCode::FORBIDDEN)
    }
}
