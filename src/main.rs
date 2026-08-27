use std::{
    collections::HashMap,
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
use better_auth::integrations::axum::AxumIntegration;
use better_auth::plugins::RolePermissions;
use better_auth::plugins::{AdminPlugin, EmailPasswordPlugin, SessionManagementPlugin};
use better_auth::prelude::{AuthRequest, AuthUser, HttpMethod, UpdateUser};
use better_auth::seaorm::{Database, SeaOrmStore};
use better_auth::{AuthConfig, BetterAuth};
use tokio::net::TcpListener;

mod auth_schema;
mod db;
mod models;
mod routes;

use auth_schema::{AppAuthSchema, run_app_migrations};
use db::products::ProductDb;
use routes::{auth, products};

const DEFAULT_PORT: u16 = 8080;
const MIN_AUTH_SECRET_LENGTH: usize = 32;

type AppResult<T> = Result<T, Box<dyn Error + Send + Sync>>;

#[derive(Clone)]
struct AppState {
    auth: Arc<BetterAuth<AppAuthSchema>>,
    products: Arc<ProductDb>,
}

impl axum::extract::FromRef<AppState> for Arc<BetterAuth<AppAuthSchema>> {
    fn from_ref(state: &AppState) -> Self {
        state.auth.clone()
    }
}

impl axum::extract::FromRef<AppState> for Arc<ProductDb> {
    fn from_ref(state: &AppState) -> Self {
        state.products.clone()
    }
}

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
    let auth_database = Database::connect(&database_url).await?;
    let bootstrap_admin_email = env::var("AUTH_ADMIN_EMAIL").ok();
    run_app_migrations(&auth_database).await?;

    let auth_secret = env::var("AUTH_SECRET").map_err(|err| {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("AUTH_SECRET must be set in .env or the environment: {err}"),
        )
    })?;
    if auth_secret.trim().len() < MIN_AUTH_SECRET_LENGTH {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("AUTH_SECRET must be at least {MIN_AUTH_SECRET_LENGTH} characters long"),
        )
        .into());
    }

    let base_url = env::var("AUTH_BASE_URL").unwrap_or_else(|_| format!("http://localhost:{port}"));
    let auth_config = AuthConfig::new(auth_secret)
        .app_name("Ian")
        .base_url(base_url)
        .base_path("/auth")
        .password_min_length(8);
    let auth_store = SeaOrmStore::<AppAuthSchema>::new(auth_config.clone(), auth_database);

    let auth = Arc::new(
        BetterAuth::<AppAuthSchema>::new(auth_config)
            .store(auth_store)
            .plugin(EmailPasswordPlugin::new().enable_signup(true))
            .plugin(SessionManagementPlugin::new())
            .plugin(
                AdminPlugin::new()
                    .default_role("viewer")
                    .admin_roles(vec!["admin".to_string()])
                    .roles(product_roles()),
            )
            .build()
            .await?,
    );

    if let Some(admin_email) = bootstrap_admin_email.as_deref() {
        ensure_bootstrap_admin(&auth, admin_email).await?;
    }

    let app_state = AppState {
        auth: auth.clone(),
        products: product_db,
    };

    let app = Router::new()
        .route("/", get(root))
        .route("/health", get(health))
        .route("/api/session", get(auth::current_session))
        .route("/static/index.html", get(index))
        .nest(
            "/auth",
            app_state.auth.clone().axum_router_with_state::<AppState>(),
        )
        .nest("/api/products", products::router::<AppState>())
        .fallback(not_found)
        .with_state(app_state);

    let listener = TcpListener::bind(addr).await.map_err(|err| {
        io::Error::new(
            err.kind(),
            format!("failed to bind HTTP server to {addr}: {err}"),
        )
    })?;

    println!("HTTP server listening on http://{addr}");

    axum::serve(listener, app)
        .await
        .map_err(|err| io::Error::other(format!("HTTP server stopped with an error: {err}")))?;

    Ok(())
}

fn product_roles() -> HashMap<String, RolePermissions> {
    HashMap::from([
        (
            "admin".to_string(),
            RolePermissions::new()
                .allow(
                    "user",
                    [
                        "create",
                        "list",
                        "set-role",
                        "ban",
                        "impersonate",
                        "delete",
                        "set-password",
                        "get",
                        "update",
                    ],
                )
                .allow("session", ["list", "revoke", "delete"])
                .allow("product", ["read", "create", "update", "delete"]),
        ),
        (
            "editor".to_string(),
            RolePermissions::new().allow("product", ["read", "create", "update", "delete"]),
        ),
        (
            "viewer".to_string(),
            RolePermissions::new().allow("product", ["read"]),
        ),
    ])
}

async fn ensure_bootstrap_admin(
    auth: &Arc<BetterAuth<AppAuthSchema>>,
    email: &str,
) -> AppResult<()> {
    let existing_user = auth.store().get_user_by_email(email).await?;
    let user = if let Some(user) = existing_user {
        user
    } else {
        let password = env::var("AUTH_ADMIN_PASSWORD").map_err(|_| {
            io::Error::new(
                io::ErrorKind::InvalidInput,
                "AUTH_ADMIN_PASSWORD is required when AUTH_ADMIN_EMAIL does not exist yet",
            )
        })?;
        if password.len() < 8 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "AUTH_ADMIN_PASSWORD must be at least 8 characters long",
            )
            .into());
        }

        let mut headers = HashMap::new();
        headers.insert("content-type".to_string(), "application/json".to_string());
        let body = serde_json::to_vec(&serde_json::json!({
            "name": "Administrator",
            "email": email,
            "password": password,
        }))?;
        let response = auth
            .handle_request(AuthRequest::from_parts(
                HttpMethod::Post,
                "/auth/sign-up/email".to_string(),
                headers,
                Some(body),
                HashMap::new(),
            ))
            .await?;
        if response.status >= 400 {
            return Err(io::Error::other(format!(
                "bootstrap admin signup failed with status {}",
                response.status
            ))
            .into());
        }

        auth.store()
            .get_user_by_email(email)
            .await?
            .ok_or_else(|| io::Error::other("bootstrap admin signup did not create a user"))?
    };

    if user.role() != Some("admin") {
        auth.store()
            .update_user(
                &user.id(),
                UpdateUser {
                    role: Some("admin".to_string()),
                    ..Default::default()
                },
            )
            .await?;
    }

    Ok(())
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
    "Server is running. Try GET /health, GET /auth/ok, or GET /api/products.\n"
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
            "No route for {uri}. Try GET /, GET /health, GET /auth/ok, or GET /api/products.\n"
        ),
    )
}
