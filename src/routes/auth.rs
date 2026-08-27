use axum::{Json, response::IntoResponse};
use better_auth::integrations::axum::OptionalSession;
use better_auth::prelude::AuthUser;
use tracing::debug;

use crate::auth_schema::AppAuthSchema;

pub async fn current_session(session: OptionalSession<AppAuthSchema>) -> impl IntoResponse {
    let response = session
        .0
        .map(|session| {
            debug!(
                user_id = %session.user.id(),
                role = ?session.user.role(),
                "authenticated session inspected"
            );
            serde_json::json!({
                "authenticated": true,
                "user": {
                    "id": session.user.id(),
                    "name": session.user.name(),
                    "email": session.user.email(),
                    "role": session.user.role().unwrap_or("viewer"),
                }
            })
        })
        .unwrap_or_else(|| {
            debug!("anonymous session inspected");
            serde_json::json!({
                "authenticated": false,
                "user": null,
            })
        });

    Json(response)
}
