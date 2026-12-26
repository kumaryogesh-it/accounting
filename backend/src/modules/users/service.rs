use sqlx::PgPool;
use uuid::Uuid;

use crate::common::error::AppError;
use crate::modules::users::model::UserProfile;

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
}
