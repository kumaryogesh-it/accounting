use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};

/// Standard pagination query parameters.
#[derive(Debug, Clone, Deserialize, IntoParams)]
pub struct PaginationParams {
    #[serde(default = "default_page")]
    pub page: i64,
    #[serde(default = "default_per_page")]
    pub per_page: i64,
}

fn default_page() -> i64 {
    1
}

fn default_per_page() -> i64 {
    25
}

impl PaginationParams {
    pub fn normalized(&self) -> (i64, i64, i64) {
        let page = self.page.max(1);
        let per_page = self.per_page.clamp(1, 100);
        let offset = (page - 1) * per_page;
        (page, per_page, offset)
    }
}

/// Standard paginated response envelope.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct PaginatedResponse<T> {
    pub items: Vec<T>,
    pub page: i64,
    pub per_page: i64,
    pub total: i64,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pagination_normalizes_bounds_and_computes_offset() {
        let p = PaginationParams {
            page: 0,
            per_page: 500,
        };
        assert_eq!(p.normalized(), (1, 100, 0));

        let p2 = PaginationParams {
            page: -3,
            per_page: 0,
        };
        assert_eq!(p2.normalized(), (1, 1, 0));

        let p3 = PaginationParams {
            page: 3,
            per_page: 25,
        };
        assert_eq!(p3.normalized(), (3, 25, 50));
    }
}
