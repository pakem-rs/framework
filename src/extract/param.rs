//! Pembungkus extractor tipis Pakem di atas Axum 0.8 dengan format error seragam.
//! Thin Pakem extractor wrappers over Axum 0.8 with consistent error responses.

use std::ops::{Deref, DerefMut};

use axum::extract::{FromRequest, FromRequestParts, Json, Path, Query, Request as AxumRequest};
use axum::http::StatusCode;
use axum::http::request::Parts;
use axum::response::{IntoResponse, Response};
use serde::de::DeserializeOwned;

/// Format error seragam untuk kegagalan ekstraksi parameter/query/JSON.
///
/// Unified rejection payload for parameter, query, and JSON extraction failures.
#[derive(Debug)]
pub struct ExtractRejection {
    pub status: StatusCode,
    pub code: &'static str,
    pub message: String,
}

impl IntoResponse for ExtractRejection {
    fn into_response(self) -> Response {
        (
            self.status,
            Json(serde_json::json!({
                "status": "error",
                "code": self.code,
                "message": self.message
            })),
        )
            .into_response()
    }
}

/// Pengganti `axum::extract::Path<T>` milik Pakem (zero-cost di jalur sukses).
///
/// Pakem's URL path parameter wrapper (replaces `axum::extract::Path<T>`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Param<T>(pub T);

impl<T> Param<T> {
    /// Mengambil nilai asli di dalam `Param`. / Unwraps the inner value.
    #[inline]
    pub fn into_inner(self) -> T {
        self.0
    }
}

impl Param<String> {
    /// Decode isi parameter sebagai RFC 3986 percent-encoding.
    ///
    /// Decodes the parameter value using RFC 3986 percent-encoding.
    pub fn percent_decoded(&self) -> Result<String, crate::url::UrlCodecError> {
        crate::url::percent_decode(&self.0)
    }

    /// Decode isi parameter sebagai Base64URL token (strict).
    ///
    /// Strictly decodes the parameter value as an unpadded Base64URL token.
    pub fn token_decoded(&self) -> Result<String, crate::url::UrlCodecError> {
        crate::url::token_decode(&self.0)
    }

    /// Decode token Base64URL atau fallback ke teks mentah (URL lama dengan `/`).
    ///
    /// Decodes a Base64URL token, falling back to raw trimmed text for legacy URLs.
    pub fn token_or_raw(&self) -> String {
        crate::url::decode_token_or_raw(&self.0)
    }
}

impl<T> Deref for Param<T> {
    type Target = T;
    #[inline]
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl<T> DerefMut for Param<T> {
    #[inline]
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.0
    }
}

impl<T, S> FromRequestParts<S> for Param<T>
where
    T: DeserializeOwned + Send,
    S: Send + Sync,
{
    type Rejection = ExtractRejection;

    #[inline]
    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        match Path::<T>::from_request_parts(parts, state).await {
            Ok(Path(value)) => Ok(Self(value)),
            Err(err) => Err(ExtractRejection {
                status: err.status(),
                code: "INVALID_PARAM",
                message: format!("Parameter URL tidak valid: {}", err.body_text()),
            }),
        }
    }
}

/// Pengganti `axum::extract::Query<T>` milik Pakem.
///
/// Pakem's query-string wrapper (replaces `axum::extract::Query<T>`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QueryInput<T>(pub T);

impl<T, S> FromRequestParts<S> for QueryInput<T>
where
    T: DeserializeOwned + Send,
    S: Send + Sync,
{
    type Rejection = ExtractRejection;

    #[inline]
    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        match Query::<T>::from_request_parts(parts, state).await {
            Ok(Query(value)) => Ok(Self(value)),
            Err(err) => Err(ExtractRejection {
                status: err.status(),
                code: "INVALID_QUERY",
                message: format!("Parameter query tidak valid: {}", err.body_text()),
            }),
        }
    }
}

/// Pengganti `axum::extract::Json<T>` milik Pakem.
///
/// Pakem's JSON body wrapper (replaces `axum::extract::Json<T>`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct JsonInput<T>(pub T);

impl<T, S> FromRequest<S> for JsonInput<T>
where
    T: DeserializeOwned + Send,
    S: Send + Sync,
{
    type Rejection = ExtractRejection;

    #[inline]
    async fn from_request(req: AxumRequest, state: &S) -> Result<Self, Self::Rejection> {
        match Json::<T>::from_request(req, state).await {
            Ok(Json(value)) => Ok(Self(value)),
            Err(err) => Err(ExtractRejection {
                status: err.status(),
                code: "INVALID_JSON",
                message: format!("Payload JSON tidak valid: {}", err.body_text()),
            }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{JsonInput, Param, QueryInput};
    use axum::Router;
    use axum::body::Body;
    use axum::http::{Request, StatusCode};
    use axum::routing::{get, post};
    use serde::Deserialize;
    use tower::ServiceExt;

    #[derive(Deserialize)]
    struct PageQuery {
        page: u32,
    }

    #[derive(Deserialize)]
    struct CreateBody {
        name: String,
    }

    #[tokio::test]
    async fn param_wrapper_extracts_and_decodes_tokens() {
        let app = Router::new().route(
            "/spj/{token}",
            get(|Param(token): Param<String>| async move {
                let decoded = Param(token).token_or_raw();
                decoded
            }),
        );

        let token = crate::url::token_encode("SPJ/2026/11/160");
        let res = app
            .oneshot(
                Request::builder()
                    .uri(format!("/spj/{token}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(res.status(), StatusCode::OK);
        let body = axum::body::to_bytes(res.into_body(), usize::MAX)
            .await
            .unwrap();
        assert_eq!(std::str::from_utf8(&body).unwrap(), "SPJ/2026/11/160");
    }

    #[tokio::test]
    async fn query_and_json_wrappers_return_unified_rejection_on_error() {
        let app = Router::new()
            .route(
                "/items",
                get(|QueryInput(q): QueryInput<PageQuery>| async move { q.page.to_string() }),
            )
            .route(
                "/items",
                post(|JsonInput(b): JsonInput<CreateBody>| async move { b.name }),
            );

        let bad_q = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/items?page=abc")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(bad_q.status(), StatusCode::BAD_REQUEST);

        let bad_j = app
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/items")
                    .header("content-type", "application/json")
                    .body(Body::from("{invalid"))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(bad_j.status(), StatusCode::BAD_REQUEST);
    }
}
