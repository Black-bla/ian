use std::{
    env,
    error::Error,
    io,
    net::{Ipv4Addr, SocketAddr},
    sync::Arc,
};

use axum::{
    Router,
    extract::OriginalUri,
    http::StatusCode,
    response::{Html, IntoResponse},
    routing::get,
};
use tokio::net::TcpListener;

mod db;
mod models;
mod routes;

use db::products::ProductDb;
use routes::products;

const DEFAULT_PORT: u16 = 8080;

type AppResult<T> = Result<T, Box<dyn Error + Send + Sync>>;

#[tokio::main]
async fn main() -> AppResult<()> {
    dotenvy::dotenv().ok();

    let port = configured_port()?;
    let addr = SocketAddr::from((Ipv4Addr::UNSPECIFIED, port));
    let database_url = env::var("DATABASE_URL").map_err(|err| {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("DATABASE_URL must be set in .env or the environment: {err}"),
        )
    })?;
    let product_db = Arc::new(ProductDb::connect(&database_url).await?);

    let listener = TcpListener::bind(addr).await.map_err(|err| {
        io::Error::new(
            err.kind(),
            format!("failed to bind HTTP server to {addr}: {err}"),
        )
    })?;

    println!("HTTP server listening on http://{addr}");

    axum::serve(listener, app(product_db))
        .await
        .map_err(|err| io::Error::other(format!("HTTP server stopped with an error: {err}")))?;

    Ok(())
}

fn app(product_db: Arc<ProductDb>) -> Router {
    Router::new()
        .route("/", get(root))
        .route("/health", get(health))
        .route("/static/index.html", get(index))
        .nest("/api/products", products::router(product_db))
        .fallback(not_found)
}

fn configured_port() -> AppResult<u16> {
    match env::var("PORT") {
        Ok(raw_port) if raw_port.trim().is_empty() => Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "PORT is set but empty; unset it or provide a value from 1 to 65535",
        )
        .into()),
        Ok(raw_port) => {
            let port = raw_port.parse::<u16>().map_err(|err| {
                io::Error::new(
                    io::ErrorKind::InvalidInput,
                    format!(
                        "invalid PORT value {raw_port:?}; expected a value from 1 to 65535: {err}"
                    ),
                )
            })?;

            if port == 0 {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidInput,
                    "invalid PORT value 0; expected a value from 1 to 65535",
                )
                .into());
            }

            Ok(port)
        }
        Err(env::VarError::NotPresent) => Ok(DEFAULT_PORT),
        Err(env::VarError::NotUnicode(_)) => {
            Err(io::Error::new(io::ErrorKind::InvalidInput, "PORT must be valid Unicode").into())
        }
    }
}

async fn root() -> &'static str {
    "Server is running. Try GET /health or GET /api/products.\n"
}

async fn health() -> StatusCode {
    StatusCode::NO_CONTENT
}

async fn index() -> Html<&'static str> {
    Html(include_str!("../static/index.html"))
}

async fn not_found(OriginalUri(uri): OriginalUri) -> impl IntoResponse {
    (
        StatusCode::NOT_FOUND,
        format!(
            "No route for {uri}. Try GET /, GET /health, GET /api/products, or GET /static/index.html.\n"
        ),
    )
}
