//! Runtime untuk WP7: `#[middleware]` (`MiddlewareNext`) dan `#[provider]` (`App`, `ProviderEntry`).

use crate::core::application::{AppState, Application};
use crate::core::runtime::{Ctx, PakemController, ResponseMode};
use axum::{
    Json,
    body::Body,
    extract::{FromRequestParts, RawPathParams},
    http::StatusCode,
    response::{IntoResponse, Response},
};
use axum_csrf::CsrfToken;
use serde_json::json;
use std::collections::HashMap;
use std::future::Future;
use std::pin::Pin;
use tower_sessions::Session;

/// Hasil eksekusi `#[middleware]` (`Next::continue_()` atau `Next::deny(status, pesan)`).
#[derive(Debug, Clone)]
pub enum MiddlewareNext {
    Continue,
    Deny(StatusCode, String),
}

impl MiddlewareNext {
    pub fn continue_() -> Self {
        Self::Continue
    }

    pub fn deny(status: u16, message: impl Into<String>) -> Self {
        let code = StatusCode::from_u16(status).unwrap_or(StatusCode::FORBIDDEN);
        Self::Deny(code, message.into())
    }

    pub fn into_deny_response(code: StatusCode, msg: String) -> Response {
        (
            code,
            Json(json!({
                "success": false,
                "error": msg
            })),
        )
            .into_response()
    }
}

/// Bangun `Ctx` tanpa mengonsumsi body `axum::extract::Request` untuk kebutuhan middleware.
pub async fn build_middleware_ctx(
    req: &mut axum::extract::Request,
    state: &AppState,
) -> Ctx {
    let (mut parts, _) = axum::http::Request::builder()
        .method(req.method().clone())
        .uri(req.uri().clone())
        .version(req.version())
        .body(())
        .unwrap_or_else(|_| axum::http::Request::new(()))
        .into_parts();
    parts.headers = req.headers().clone();
    parts.extensions = req.extensions().clone();

    let session = parts.extensions.get::<Session>().cloned();
    let csrf_token = CsrfToken::from_request_parts(&mut parts, state).await.ok();
    let route = match RawPathParams::from_request_parts(&mut parts, state).await {
        Ok(raw) => raw
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect::<HashMap<String, String>>(),
        Err(_) => HashMap::new(),
    };

    Ctx::from_parts_and_body(
        parts,
        Body::empty(),
        route,
        state.clone(),
        session,
        csrf_token,
        ResponseMode::Api,
    )
}

pub type MiddlewareLayerFn =
    Box<dyn Fn(axum::Router<AppState>, AppState) -> axum::Router<AppState> + Send + Sync>;

/// Pembangun aplikasi sederhana yang diterima oleh `#[provider]` (`register(app: &mut App)` / `boot(app: &mut App)`).
pub struct App {
    pub(crate) routers: Vec<axum::Router<AppState>>,
    pub(crate) layers: Vec<MiddlewareLayerFn>,
}

impl Default for App {
    fn default() -> Self {
        Self::new()
    }
}

impl App {
    pub fn new() -> Self {
        Self {
            routers: Vec::new(),
            layers: Vec::new(),
        }
    }

    /// Daftarkan controller ke aplikasi (`app.resource("posts", PostController)` atau `app.mount(PostController)`).
    pub fn resource<C: PakemController>(&mut self, _name: &str, _controller: C) -> &mut Self {
        match C::routes().into_axum_router() {
            Ok(r) => self.routers.push(r),
            Err(msg) => panic!("{}", msg),
        }
        self
    }

    /// Daftarkan controller ke aplikasi (`app.mount(PostController)`).
    pub fn mount<C: PakemController>(&mut self, controller: C) -> &mut Self {
        self.resource("", controller)
    }

    /// Pasang middleware `#[middleware]` ke seluruh router yang terdaftar pada `App`.
    pub fn middleware<F, Fut>(&mut self, mw: F) -> &mut Self
    where
        F: Fn(axum::extract::State<AppState>, axum::extract::Request, axum::middleware::Next) -> Fut
            + Clone
            + Send
            + Sync
            + 'static,
        Fut: Future<Output = Response> + Send + 'static,
    {
        self.layers.push(Box::new(move |router, state| {
            let f = mw.clone();
            router.layer(axum::middleware::from_fn_with_state(
                state,
                move |st: axum::extract::State<AppState>,
                      req: axum::extract::Request,
                      next: axum::middleware::Next| {
                    let f_inner = f.clone();
                    Box::pin(f_inner(st, req, next))
                        as Pin<Box<dyn Future<Output = Response> + Send>>
                },
            ))
        }));
        self
    }

    /// Bangun `axum::Router<AppState>` gabungan beserta seluruh layer middleware-nya.
    pub fn into_axum_router(self, state: AppState) -> axum::Router<AppState> {
        let mut combined = axum::Router::new();
        for r in self.routers {
            combined = combined.merge(r);
        }
        for layer_fn in self.layers {
            combined = layer_fn(combined, state.clone());
        }
        combined
    }

    /// Terapkan ke `Application` builder.
    pub fn apply_to(self, app: Application, state: AppState) -> Application {
        app.with_raw_router(self.into_axum_router(state))
    }
}

/// Entri pendaftaran provider otomatis lewat `inventory`.
pub struct ProviderEntry {
    pub name: &'static str,
    pub register_fn: fn(&mut App),
    pub boot_fn: fn(&mut App),
}

impl ProviderEntry {
    pub const fn new(
        name: &'static str,
        register_fn: fn(&mut App),
        boot_fn: fn(&mut App),
    ) -> Self {
        Self {
            name,
            register_fn,
            boot_fn,
        }
    }
}

inventory::collect!(ProviderEntry);

/// Jalankan fase `register` lalu `boot` untuk semua `#[provider]` terdaftar.
pub fn run_all_providers(app: &mut App) {
    let entries: Vec<&ProviderEntry> = inventory::iter::<ProviderEntry>.into_iter().collect();
    for entry in &entries {
        (entry.register_fn)(app);
    }
    for entry in &entries {
        (entry.boot_fn)(app);
    }
}
