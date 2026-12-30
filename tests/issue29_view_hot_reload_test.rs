use pakem::core::view::{BladeContext, BladeEngine, ViewEngine};
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

static TEST_COUNTER: AtomicUsize = AtomicUsize::new(0);

struct TempViewsDir(PathBuf);

impl TempViewsDir {
    fn new(prefix: &str) -> Self {
        let id = TEST_COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "pakem_issue29_{}_{}_{}",
            prefix,
            std::process::id(),
            id
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("layouts")).unwrap();
        fs::create_dir_all(dir.join("partials")).unwrap();
        Self(dir)
    }

    fn write(&self, rel: &str, content: &str) {
        let full = self.0.join(rel);
        if let Some(parent) = full.parent() {
            fs::create_dir_all(parent).unwrap();
        }
        fs::write(full, content).unwrap();
    }
}

impl Drop for TempViewsDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn dev_disk_resolver_hot_reloads_child_layout_and_transitive_partial() {
    let views = TempViewsDir::new("hot_reload");
    views.write(
        "page.blade.rs",
        "@extends('layouts/app.blade.rs')\n@section('body')\nBODY_V1\n@endsection",
    );
    views.write(
        "layouts/app.blade.rs",
        "<main>@include('partials/nav.blade.rs')|@yield('body')</main>",
    );
    views.write("partials/nav.blade.rs", "NAV_V1");

    let view = ViewEngine::from_engine(BladeEngine::empty(), None).with_views_dir(&views.0);
    let ctx = BladeContext::new();

    let out1 = view.render("page.blade.rs", &ctx);
    assert!(out1.contains("NAV_V1"), "out1={out1}");
    assert!(out1.contains("BODY_V1"), "out1={out1}");

    // Ubah dependensi transitif (partials/nav.blade.rs) -> harus otomatis ter-reload
    views.write("partials/nav.blade.rs", "NAV_V2");
    let out2 = view.render("page.blade.rs", &ctx);
    assert!(out2.contains("NAV_V2"), "out2={out2}");
    assert!(out2.contains("BODY_V1"), "out2={out2}");

    // Ubah template anak -> harus otomatis ter-reload
    views.write(
        "page.blade.rs",
        "@extends('layouts/app.blade.rs')\n@section('body')\nBODY_V2\n@endsection",
    );
    let out3 = view.render("page.blade.rs", &ctx);
    assert!(out3.contains("NAV_V2"), "out3={out3}");
    assert!(out3.contains("BODY_V2"), "out3={out3}");
}

#[test]
fn dev_disk_resolver_rejects_path_traversal() {
    let views = TempViewsDir::new("traversal");
    let secret_path = views.0.parent().unwrap().join("pakem_secret_test.txt");
    fs::write(&secret_path, "RAHASIA").unwrap();

    let view = ViewEngine::from_engine(BladeEngine::empty(), None).with_views_dir(&views.0);
    let ctx = BladeContext::new();
    let out = view.render("../pakem_secret_test.txt", &ctx);

    let _ = fs::remove_file(&secret_path);
    assert!(!out.contains("RAHASIA"), "path traversal leaked: {out}");
}

#[tokio::test]
async fn view_engine_render_with_fragment_returns_only_matching_fragment() {
    use std::sync::Arc;
    use tower_sessions::{MemoryStore, Session};

    let mut engine = BladeEngine::empty();
    engine.templates.insert(
        "items.blade.rs".to_string(),
        "<header>HEADER</header>@fragment('rows')<ul><li>{{ label }}</li></ul>@endfragment<footer>FOOTER</footer>".to_string(),
    );
    let view = ViewEngine::from_engine(engine, None);

    let mut ctx = BladeContext::new();
    ctx.insert("label", "Obat A");

    let full = view.render("items", &ctx);
    assert!(full.contains("HEADER"), "full={full}");
    assert!(full.contains("Obat A"), "full={full}");
    assert!(full.contains("FOOTER"), "full={full}");

    let partial = view.render_with_fragment("items", &ctx, Some("rows"));
    assert_eq!(partial.trim(), "<ul><li>Obat A</li></ul>");
    assert!(!partial.contains("HEADER"));
    assert!(!partial.contains("FOOTER"));

    let store = Arc::new(MemoryStore::default());
    let session = Session::new(None, store, None);
    let partial_session = view
        .render_with_session_fragment("items", ctx, &session, Some("id".to_string()), Some("rows"))
        .await;
    assert_eq!(partial_session.trim(), "<ul><li>Obat A</li></ul>");
}
