//! Test integrasi untuk WP6: `#[service]`, `#[repository]`, `#[transactional]`
//! (commit, rollback pada Err/panic, savepoint bersarang), dan `#[audit]` (`skip`, hanya saat Ok).

use axum::extract::ConnectInfo;
use axum::http::{Request as HttpRequest, StatusCode};
use pakem::core::auth::AuthUser;
use pakem::prelude::*;
use pakem::testing::{TestApp, with_context};
use serde::{Deserialize, Serialize};
use std::net::SocketAddr;
use tower::util::ServiceExt;

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct AuditInput {
    pub title: String,
    pub password: String,
}

pub struct Wp6Service;

#[service]
impl Wp6Service {
    #[transactional]
    #[audit("post.publish", skip = "password")]
    pub async fn publish_ok(input: AuditInput) -> Reply {
        table("wp6_accounts")
            .await?
            .where_eq("id", 1)
            .decrement("balance", 100)
            .await?;
        table("wp6_accounts")
            .await?
            .where_eq("id", 2)
            .increment("balance", 100)
            .await?;
        serde_json::json!({ "published": input.title })
    }

    #[transactional]
    #[audit("post.fail", skip = "password")]
    pub async fn publish_err(input: AuditInput) -> Reply {
        let _ = input;
        table("wp6_accounts")
            .await?
            .where_eq("id", 1)
            .decrement("balance", 500)
            .await?;
        Err::<(), AppError>(AppError::BadRequest("Saldo gagal".to_string()))?;
    }

    #[transactional]
    pub async fn outer_with_failing_inner_savepoint() -> Reply {
        table("wp6_accounts")
            .await?
            .where_eq("id", 1)
            .increment("balance", 50)
            .await?;

        // Inner transactional gagal -> hanya rollback sampai savepoint pakem_1, outer tetap commit
        let _ = Self::inner_savepoint_fail().await;

        serde_json::json!({ "outer_ok": true })
    }

    #[transactional]
    pub async fn inner_savepoint_fail() -> Reply {
        table("wp6_accounts")
            .await?
            .where_eq("id", 2)
            .increment("balance", 999)
            .await?;
        Err::<(), AppError>(AppError::BadRequest("Inner gagal".to_string()))?;
    }
}

pub struct Wp6Controller;

#[controller("/wp6")]
impl Wp6Controller {
    #[public]
    #[post("/publish")]
    pub async fn publish() -> Reply {
        Wp6Service::publish_ok(AuditInput {
            title: "Batik".to_string(),
            password: "rahasia_jangan_dicatat".to_string(),
        })
        .await
    }
}

async fn setup_wp6_db(app: &TestApp) {
    DB::exec(
        app.state.db(),
        "CREATE TABLE wp6_accounts (id INTEGER PRIMARY KEY, balance INTEGER NOT NULL)",
        (),
    )
    .await
    .unwrap();
    DB::exec(
        app.state.db(),
        "INSERT INTO wp6_accounts (id, balance) VALUES (1, 1000), (2, 1000)",
        (),
    )
    .await
    .unwrap();
    DB::exec(
        app.state.db(),
        "CREATE TABLE IF NOT EXISTS audit_logs (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            auditable_type TEXT NOT NULL,
            auditable_id INTEGER NOT NULL,
            action TEXT NOT NULL,
            user_id INTEGER NULL,
            old_values TEXT NULL,
            new_values TEXT NULL,
            ip_address TEXT NULL,
            user_agent TEXT NULL,
            created_at TEXT DEFAULT CURRENT_TIMESTAMP
        )",
        (),
    )
    .await
    .unwrap();
}

#[tokio::test]
async fn wp6_transactional_commit_rollback_savepoint_and_audit() {
    let app = TestApp::new().await;
    setup_wp6_db(&app).await;

    // 1. Sukses via HTTP dengan ConnectInfo & AuthUser -> commit + audit tercatat (password disaring!)
    let user = AuthUser {
        sub: "77".to_string(),
        name: "Siti".to_string(),
        email: "siti@pakem.id".to_string(),
        role: "admin".to_string(),
        permissions: vec![],
        exp: 9_999_999_999,
        iat: 0,
    };
    let router = Wp6Controller::routes()
        .into_axum_router()
        .unwrap()
        .with_state(app.state.clone());

    let mut req = HttpRequest::builder()
        .method("POST")
        .uri("/wp6/publish")
        .body(axum::body::Body::empty())
        .unwrap();
    req.extensions_mut().insert(user);
    req.extensions_mut()
        .insert(ConnectInfo("10.20.30.40:5000".parse::<SocketAddr>().unwrap()));

    let resp = router.oneshot(req).await.unwrap();
    assert_eq!(resp.status(), StatusCode::OK);

    let b1 = DB::raw(app.state.db(), "SELECT balance FROM wp6_accounts WHERE id = 1", ())
        .value_int()
        .await
        .unwrap()
        .unwrap();
    let b2 = DB::raw(app.state.db(), "SELECT balance FROM wp6_accounts WHERE id = 2", ())
        .value_int()
        .await
        .unwrap()
        .unwrap();
    assert_eq!(b1, 900);
    assert_eq!(b2, 1100);

    let audit_row = DB::raw(
        app.state.db(),
        "SELECT action, user_id, new_values, ip_address FROM audit_logs WHERE action = 'POST.PUBLISH'",
        (),
    )
    .first()
    .await
    .unwrap()
    .expect("audit_logs harus terisi saat Ok");
    assert_eq!(audit_row.int("user_id").unwrap(), 77);
    assert_eq!(audit_row.string("ip_address").unwrap(), "10.20.30.40");
    let new_vals = audit_row.string("new_values").unwrap();
    assert!(new_vals.contains("Batik"));
    assert!(
        !new_vals.contains("rahasia_jangan_dicatat"),
        "Field skip='password' tidak boleh masuk ke audit_logs: {new_vals}"
    );

    // 2. Rollback saat Err & tidak mencatat audit
    let ctx = Ctx::for_test(app.state.clone());
    with_context(ctx.clone(), async {
        let res = Wp6Service::publish_err(AuditInput {
            title: "Gagal".to_string(),
            password: "secret".to_string(),
        })
        .await;
        assert!(res.is_err());
    })
    .await;

    let b1_after_err = DB::raw(app.state.db(), "SELECT balance FROM wp6_accounts WHERE id = 1", ())
        .value_int()
        .await
        .unwrap()
        .unwrap();
    assert_eq!(b1_after_err, 900, "Saldo harus di-rollback saat Err");

    let fail_audit = DB::raw(
        app.state.db(),
        "SELECT action FROM audit_logs WHERE action = 'POST.FAIL'",
        (),
    )
    .first()
    .await
    .unwrap();
    assert!(fail_audit.is_none(), "Audit tidak boleh tercatat saat Err");

    // 3. Savepoint bersarang: inner gagal (id=2 tidak berubah), outer tetap commit (id=1 +50)
    with_context(ctx, async {
        let res = Wp6Service::outer_with_failing_inner_savepoint().await;
        assert!(res.is_ok());
    })
    .await;

    let b1_after_sp = DB::raw(app.state.db(), "SELECT balance FROM wp6_accounts WHERE id = 1", ())
        .value_int()
        .await
        .unwrap()
        .unwrap();
    let b2_after_sp = DB::raw(app.state.db(), "SELECT balance FROM wp6_accounts WHERE id = 2", ())
        .value_int()
        .await
        .unwrap()
        .unwrap();
    assert_eq!(b1_after_sp, 950);
    assert_eq!(b2_after_sp, 1100);
}
