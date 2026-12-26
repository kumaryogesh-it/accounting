use sqlx::PgPool;
use uuid::Uuid;
use validator::Validate;

use crate::common::error::AppError;
use crate::modules::users::model::{UpdateUserPreferencesRequest, UserProfile};

pub struct UserService;

impl UserService {
    pub async fn get_by_id(pool: &PgPool, user_id: Uuid) -> Result<UserProfile, AppError> {
        sqlx::query_as::<_, UserProfile>(
            r#"
            SELECT id, email, full_name, preferred_language, is_active, is_super_admin, last_login_at, created_at
            FROM users
            WHERE id = $1
            "#,
        )
        .bind(user_id)
        .fetch_optional(pool)
        .await?
        .ok_or_else(|| AppError::NotFound("User not found".to_string()))
    }

    pub async fn update_preferences(
        pool: &PgPool,
        user_id: Uuid,
        req: UpdateUserPreferencesRequest,
    ) -> Result<UserProfile, AppError> {
        req.validate()?;
        let lang = req.preferred_language.trim().to_lowercase();
        if !matches!(
            lang.as_str(),
            "en" | "ar" | "es" | "fr" | "hi" | "de" | "ja"
        ) {
            return Err(AppError::Validation(format!(
                "Unsupported language '{}'",
                lang
            )));
        }

        sqlx::query_as::<_, UserProfile>(
            r#"
            UPDATE users
            SET preferred_language = $2
            WHERE id = $1
            RETURNING id, email, full_name, preferred_language, is_active, is_super_admin, last_login_at, created_at
            "#,
        )
        .bind(user_id)
        .bind(&lang)
        .fetch_optional(pool)
        .await?
        .ok_or_else(|| AppError::NotFound("User not found".to_string()))
    }
}
