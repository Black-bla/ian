use better_auth::AuthSchema;
use better_auth::seaorm::sea_orm;
use better_auth::seaorm::sea_orm::entity::prelude::*;
use better_auth::seaorm::sea_orm::{ConnectionTrait, Schema};
use better_auth::seaorm::{AuthEntity, DatabaseConnection};
use tracing::{debug, info};

mod user {
    use super::*;

    #[derive(Clone, Debug, serde::Serialize, DeriveEntityModel, AuthEntity)]
    #[auth(role = "user")]
    #[sea_orm(table_name = "users")]
    pub struct Model {
        #[sea_orm(primary_key, auto_increment = false)]
        pub id: String,
        pub name: Option<String>,
        pub email: Option<String>,
        pub email_verified: bool,
        pub image: Option<String>,
        pub created_at: DateTimeUtc,
        pub updated_at: DateTimeUtc,
        pub role: Option<String>,
    }

    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}

    impl ActiveModelBehavior for ActiveModel {}
}

mod session {
    use super::*;

    #[derive(Clone, Debug, serde::Serialize, DeriveEntityModel, AuthEntity)]
    #[auth(role = "session")]
    #[sea_orm(table_name = "sessions")]
    pub struct Model {
        #[sea_orm(primary_key, auto_increment = false)]
        pub id: String,
        pub expires_at: DateTimeUtc,
        pub token: String,
        pub created_at: DateTimeUtc,
        pub updated_at: DateTimeUtc,
        pub ip_address: Option<String>,
        pub user_agent: Option<String>,
        pub user_id: String,
        pub active: bool,
    }

    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}

    impl ActiveModelBehavior for ActiveModel {}
}

mod account {
    use super::*;

    #[derive(Clone, Debug, serde::Serialize, DeriveEntityModel, AuthEntity)]
    #[auth(role = "account")]
    #[sea_orm(table_name = "accounts")]
    pub struct Model {
        #[sea_orm(primary_key, auto_increment = false)]
        pub id: String,
        pub account_id: String,
        pub provider_id: String,
        pub user_id: String,
        pub access_token: Option<String>,
        pub refresh_token: Option<String>,
        pub id_token: Option<String>,
        pub access_token_expires_at: Option<DateTimeUtc>,
        pub refresh_token_expires_at: Option<DateTimeUtc>,
        pub scope: Option<String>,
        pub password: Option<String>,
        pub created_at: DateTimeUtc,
        pub updated_at: DateTimeUtc,
    }

    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}

    impl ActiveModelBehavior for ActiveModel {}
}

mod verification {
    use super::*;

    #[derive(Clone, Debug, serde::Serialize, DeriveEntityModel, AuthEntity)]
    #[auth(role = "verification")]
    #[sea_orm(table_name = "verifications")]
    pub struct Model {
        #[sea_orm(primary_key, auto_increment = false)]
        pub id: String,
        pub identifier: String,
        pub value: String,
        pub expires_at: DateTimeUtc,
        pub created_at: DateTimeUtc,
        pub updated_at: DateTimeUtc,
    }

    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}

    impl ActiveModelBehavior for ActiveModel {}
}

pub struct AppAuthSchema;

impl AuthSchema for AppAuthSchema {
    type User = crate::auth_schema::user::Model;
    type Session = crate::auth_schema::session::Model;
    type Account = crate::auth_schema::account::Model;
    type Verification = crate::auth_schema::verification::Model;
}

pub async fn run_app_migrations(database: &DatabaseConnection) -> Result<(), sea_orm::DbErr> {
    let schema = Schema::new(database.get_database_backend());
    for (table, statement) in [
        (
            "users",
            schema
                .create_table_from_entity(user::Entity)
                .if_not_exists()
                .to_owned(),
        ),
        (
            "sessions",
            schema
                .create_table_from_entity(session::Entity)
                .if_not_exists()
                .to_owned(),
        ),
        (
            "accounts",
            schema
                .create_table_from_entity(account::Entity)
                .if_not_exists()
                .to_owned(),
        ),
        (
            "verifications",
            schema
                .create_table_from_entity(verification::Entity)
                .if_not_exists()
                .to_owned(),
        ),
    ] {
        debug!(table, "ensuring Better Auth table");
        database.execute(&statement).await.map_err(|error| {
            tracing::error!(table, error = %error, "failed to ensure Better Auth table");
            error
        })?;
        info!(table, "Better Auth table ready");
    }

    for (operation, sql) in [
        (
            "users role column",
            "ALTER TABLE users ADD COLUMN IF NOT EXISTS role TEXT",
        ),
        (
            "users role default",
            "ALTER TABLE users ALTER COLUMN role SET DEFAULT 'viewer'",
        ),
        (
            "existing users viewer role",
            "UPDATE users SET role = 'viewer' WHERE role IS NULL",
        ),
        (
            "users email index",
            "CREATE UNIQUE INDEX IF NOT EXISTS users_email_unique ON users (email) WHERE email IS NOT NULL",
        ),
        (
            "account provider index",
            "CREATE UNIQUE INDEX IF NOT EXISTS accounts_provider_account_unique ON accounts (provider_id, account_id)",
        ),
        (
            "session user index",
            "CREATE INDEX IF NOT EXISTS sessions_user_id_idx ON sessions (user_id)",
        ),
    ] {
        debug!(operation, "applying Better Auth database operation");
        database.execute_unprepared(sql).await.map_err(|error| {
            tracing::error!(operation, error = %error, "Better Auth database operation failed");
            error
        })?;
        info!(operation, "Better Auth database operation ready");
    }

    Ok(())
}
