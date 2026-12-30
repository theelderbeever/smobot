//! Extractors whose rejections are [`ApiError`]s, so malformed requests get the same error body
//! as every other failure.

use axum::{
    extract::{
        FromRequest, FromRequestParts,
        rejection::{JsonRejection, PathRejection},
    },
    response::{IntoResponse, Response},
};
use axum_extra::extract::QueryRejection;
use serde::Serialize;

use crate::ApiError;

/// JSON body extractor and response.
#[derive(Debug, FromRequest)]
#[from_request(via(axum::Json), rejection(ApiError))]
pub struct Json<T>(pub T);

impl<T: Serialize> IntoResponse for Json<T> {
    fn into_response(self) -> Response {
        axum::Json(self.0).into_response()
    }
}

/// Path parameter extractor.
#[derive(Debug, FromRequestParts)]
#[from_request(via(axum::extract::Path), rejection(ApiError))]
pub struct Path<T>(pub T);

/// Query string extractor. Built on `axum_extra::extract::Query`, so repeated keys
/// (`?tag=a&tag=b`) deserialize into a `Vec`.
///
/// ```
/// #[derive(serde::Deserialize)]
/// struct Filter {
///     #[serde(default)]
///     tag: Vec<String>,
/// }
///
/// async fn list(smobot_api::extract::Query(filter): smobot_api::extract::Query<Filter>) -> String {
///     filter.tag.join(",")
/// }
/// ```
#[derive(Debug, FromRequestParts)]
#[from_request(via(axum_extra::extract::Query), rejection(ApiError))]
pub struct Query<T>(pub T);

impl From<QueryRejection> for ApiError {
    fn from(rejection: QueryRejection) -> Self {
        Self::from_status(rejection.status(), None)
    }
}

impl From<JsonRejection> for ApiError {
    fn from(rejection: JsonRejection) -> Self {
        Self::from_status(rejection.status(), None)
    }
}

impl From<PathRejection> for ApiError {
    fn from(rejection: PathRejection) -> Self {
        Self::from_status(rejection.status(), None)
    }
}

#[cfg(test)]
mod tests {
    use axum::{Router, body::Body, http::Request, routing::get};
    use serde::Deserialize;
    use tower::ServiceExt;

    use super::*;

    #[derive(Deserialize)]
    struct Filter {
        #[serde(default)]
        tag: Vec<String>,
        limit: Option<u32>,
    }

    async fn status(uri: &str) -> (u16, String) {
        let app = Router::new().route(
            "/",
            get(|Query(filter): Query<Filter>| async move {
                format!("{}|{:?}", filter.tag.join(","), filter.limit)
            }),
        );
        let response = app
            .oneshot(Request::get(uri).body(Body::empty()).unwrap())
            .await
            .unwrap();
        let status = response.status().as_u16();
        let body = axum::body::to_bytes(response.into_body(), 1024)
            .await
            .unwrap();
        (status, String::from_utf8(body.to_vec()).unwrap())
    }

    #[tokio::test]
    async fn repeated_keys_become_a_vec() {
        assert_eq!(
            status("/?tag=a&tag=b&limit=2").await,
            (200, "a,b|Some(2)".to_owned())
        );
        assert_eq!(status("/").await, (200, "|None".to_owned()));
        assert_eq!(status("/?limit=many").await.0, 400);
    }
}
