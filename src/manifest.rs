//! Pakem Manifest — Zero-Alloc SlotMeta, Inventory Registry & AI-Friendly Export (Core 4)
//!
//! Seluruh deskriptor yang dikirim ke `inventory` bersifat `'static`, `Copy`, dan bebas alokasi heap.
//! Runtime menyusun, menyortir secara deterministik, memvalidasi integritas, dan mengekspor
//! `pakem-manifest.json` atau `pakem-manifest.md` tanpa membocorkan secret/DSN.

use pakem_blade::analyzer::analyze_dir;
use pakem_blade::diagnostic::{Diagnostic, DiagnosticBag, InputType, SourceTable};
pub use pakem_blade::meta::{InputMeta, ManifestEntry, SlotKind, SlotMeta};
use serde::Serialize;
use std::borrow::Cow;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Component, Path, PathBuf};

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct ManifestInput {
    pub name: Cow<'static, str>,
    #[serde(rename = "type")]
    pub ty: &'static str,
    pub required: bool,
    pub rules: Cow<'static, str>,
    pub label: Cow<'static, str>,
    pub description: Cow<'static, str>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct ManifestRoute {
    pub method: &'static str,
    pub path: &'static str,
    pub name: &'static str,
    pub controller: &'static str,
    pub handler: &'static str,
    pub auth: &'static str,
    pub middleware: Vec<&'static str>,
    pub request_type: Option<&'static str>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct ManifestRequest {
    pub type_name: &'static str,
    pub model: Option<&'static str>,
    pub fields: Vec<ManifestInput>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct ManifestSlot {
    pub id: Cow<'static, str>,
    pub kind: SlotKind,
    pub description: Cow<'static, str>,
    pub example: Cow<'static, str>,
    pub inputs: Vec<ManifestInput>,
}

/// Dokumen manifest lengkap yang deterministik dan ramah token untuk AI/tooling.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct PakemManifest {
    pub kind: &'static str,
    pub schema_version: u32,
    pub pakem_version: &'static str,
    pub routes: Vec<ManifestRoute>,
    pub requests: Vec<ManifestRequest>,
    pub slots: Vec<ManifestSlot>,
}

/// Hasil build manifest beserta diagnostik integritasnya.
#[derive(Debug)]
pub struct ManifestBuildResult {
    pub manifest: PakemManifest,
    pub diagnostics: DiagnosticBag,
    pub table: SourceTable,
}

fn input_type_str(ty: InputType) -> &'static str {
    match ty {
        InputType::Str => "str",
        InputType::Int => "int",
        InputType::Float => "float",
        InputType::Bool => "bool",
        InputType::Date => "date",
        InputType::List => "list",
        InputType::Map => "map",
        InputType::AnyHtml => "any_html",
    }
}

fn convert_inputs(inputs: &[InputMeta]) -> Vec<ManifestInput> {
    inputs
        .iter()
        .map(|i| ManifestInput {
            name: Cow::Borrowed(i.name),
            ty: input_type_str(i.ty),
            required: i.required,
            rules: Cow::Borrowed(i.rules),
            label: Cow::Borrowed(i.label),
            description: Cow::Borrowed(i.description),
        })
        .collect()
}

/// Bangun manifest dari seluruh `ManifestEntry` yang terdaftar di `inventory`.
pub fn build_manifest() -> ManifestBuildResult {
    let entries: Vec<ManifestEntry> = inventory::iter::<ManifestEntry>().copied().collect();
    build_manifest_from_entries(&entries)
}

/// Bangun manifest lengkap dari `inventory` sekaligus komponen Blade di `views_dir` (`SlotKind::Component`).
pub fn build_manifest_with_views(views_dir: impl AsRef<Path>) -> ManifestBuildResult {
    let mut res = build_manifest();
    let views_path = views_dir.as_ref();
    if !views_path.is_dir() {
        return res;
    }

    let analysis = analyze_dir(views_path);
    let mut existing_ids: HashSet<String> = res
        .manifest
        .slots
        .iter()
        .filter(|s| s.kind == SlotKind::Component)
        .map(|s| s.id.to_string())
        .collect();

    for comp in analysis.components {
        let slot_id = format!("component.{}", comp.name);
        if !existing_ids.insert(slot_id.clone()) {
            continue;
        }
        let mut inputs = Vec::new();
        for (prop_name, required) in comp.props {
            inputs.push(ManifestInput {
                name: Cow::Owned(prop_name),
                ty: "str",
                required,
                rules: Cow::Borrowed(if required { "required" } else { "" }),
                label: Cow::Borrowed(""),
                description: Cow::Borrowed("Component prop"),
            });
        }
        for sname in comp.slots {
            inputs.push(ManifestInput {
                name: Cow::Owned(format!("slot:{sname}")),
                ty: "any_html",
                required: false,
                rules: Cow::Borrowed(""),
                label: Cow::Borrowed(""),
                description: Cow::Borrowed("Component slot"),
            });
        }
        res.manifest.slots.push(ManifestSlot {
            id: Cow::Owned(slot_id),
            kind: SlotKind::Component,
            description: Cow::Owned(comp.file_key),
            example: Cow::Owned(format!("<x-{} />", comp.name)),
            inputs,
        });
    }

    res.manifest
        .slots
        .sort_by(|a, b| (a.kind, a.id.as_ref()).cmp(&(b.kind, b.id.as_ref())));
    res
}

/// Bangun manifest secara deterministik dari slice `ManifestEntry` (juga berguna untuk unit testing).
pub fn build_manifest_from_entries(entries: &[ManifestEntry]) -> ManifestBuildResult {
    let mut routes = Vec::new();
    let mut requests = Vec::new();
    let mut slots = Vec::new();
    let mut diagnostics = DiagnosticBag::new();
    let table = SourceTable::new();

    for entry in entries {
        match *entry {
            ManifestEntry::Route {
                method,
                path,
                name,
                controller,
                handler,
                auth,
                middleware,
                request_type,
            } => {
                routes.push(ManifestRoute {
                    method,
                    path,
                    name,
                    controller,
                    handler,
                    auth,
                    middleware: middleware.to_vec(),
                    request_type,
                });
            }
            ManifestEntry::Request {
                type_name,
                model,
                fields,
            } => {
                requests.push(ManifestRequest {
                    type_name,
                    model,
                    fields: convert_inputs(fields),
                });
            }
            ManifestEntry::Slot(slot) => {
                slots.push(ManifestSlot {
                    id: Cow::Borrowed(slot.id),
                    kind: slot.kind,
                    description: Cow::Borrowed(slot.description),
                    example: Cow::Borrowed(slot.example),
                    inputs: convert_inputs(slot.inputs),
                });
            }
        }
    }

    // Urutkan deterministik agar diff Git selalu identik
    routes.sort_by(|a, b| {
        (a.path, a.method, a.controller, a.handler).cmp(&(b.path, b.method, b.controller, b.handler))
    });
    requests.sort_by(|a, b| a.type_name.cmp(b.type_name));
    slots.sort_by(|a, b| (a.kind, a.id.as_ref()).cmp(&(b.kind, b.id.as_ref())));

    // Validasi integritas
    let mut seen_route_keys: HashMap<(&'static str, &'static str), (&'static str, &'static str)> =
        HashMap::new();
    let mut seen_route_names: HashSet<&'static str> = HashSet::new();
    for r in &routes {
        if let Some((prev_ctrl, prev_handler)) =
            seen_route_keys.insert((r.method, r.path), (r.controller, r.handler))
        {
            diagnostics.push(
                Diagnostic::error(
                    "MAN-E001",
                    format!(
                        "Duplikasi registrasi route {} {} ({}::{} vs {}::{})",
                        r.method, r.path, prev_ctrl, prev_handler, r.controller, r.handler
                    ),
                )
                .with_hint("Pastikan kombinasi (method, path) unik di seluruh controller"),
            );
        }

        if !r.name.is_empty() && !seen_route_names.insert(r.name) {
            diagnostics.push(
                Diagnostic::warning(
                    "MAN-W001",
                    format!("Duplikasi nama route '{}' pada {} {}", r.name, r.method, r.path),
                )
                .with_hint("Gunakan nama route yang unik"),
            );
        }

        if matches!(r.method, "POST" | "PUT" | "PATCH" | "DELETE") && r.auth.trim().is_empty() {
            diagnostics.push(
                Diagnostic::warning(
                    "MAN-W002",
                    format!(
                        "Route mutasi {} {} ({}::{}) belum memiliki anotasi #[authorize], #[can], atau #[public]",
                        r.method, r.path, r.controller, r.handler
                    ),
                )
                .with_hint("Tambahkan #[authorize(...)] atau #[public] untuk kejelasan kontrak keamanan"),
            );
        }
    }

    let mut seen_slots: HashSet<(SlotKind, String)> = HashSet::new();
    for s in &slots {
        if !seen_slots.insert((s.kind, s.id.to_string())) {
            diagnostics.push(
                Diagnostic::error(
                    "MAN-E002",
                    format!("Duplikasi SlotMeta id '{}' pada kategori '{}'", s.id, s.kind.as_str()),
                )
                .with_hint("Gunakan id slot yang unik per kategori"),
            );
        }
    }

    ManifestBuildResult {
        manifest: PakemManifest {
            kind: "pakem-app-manifest",
            schema_version: 1,
            pakem_version: env!("CARGO_PKG_VERSION"),
            routes,
            requests,
            slots,
        },
        diagnostics,
        table,
    }
}

/// Serialisasi manifest ke JSON (minified secara default untuk efisiensi token).
pub fn manifest_to_json(manifest: &PakemManifest, pretty: bool) -> Result<String, serde_json::Error> {
    if pretty {
        serde_json::to_string_pretty(manifest)
    } else {
        serde_json::to_string(manifest)
    }
}

/// Render manifest menjadi ringkasan tabel Markdown ringkas (1 baris per item).
pub fn manifest_to_markdown(manifest: &PakemManifest) -> String {
    let mut out = String::new();
    out.push_str(&format!(
        "# Pakem Manifest (schema v{}, pakem {})\n\n",
        manifest.schema_version, manifest.pakem_version
    ));

    out.push_str("## Routes\n| Method | Path | Handler | Auth | Request |\n|---|---|---|---|---|\n");
    for r in &manifest.routes {
        let auth = if r.auth.is_empty() { "-" } else { r.auth };
        let req = r.request_type.unwrap_or("-");
        out.push_str(&format!(
            "| {} | `{}` | `{}::{}` | `{}` | `{}` |\n",
            r.method, r.path, r.controller, r.handler, auth, req
        ));
    }

    out.push_str("\n## Requests\n| Type | Model | Fields |\n|---|---|---|\n");
    for req in &manifest.requests {
        let model = req.model.unwrap_or("-");
        let fields: Vec<String> = req
            .fields
            .iter()
            .map(|f| {
                let req_mark = if f.required { "*" } else { "" };
                format!("{}{}:{}", f.name, req_mark, f.ty)
            })
            .collect();
        out.push_str(&format!(
            "| `{}` | `{}` | {} |\n",
            req.type_name,
            model,
            fields.join(", ")
        ));
    }

    out.push_str("\n## Slots\n| Kind | ID | Description |\n|---|---|---|\n");
    for s in &manifest.slots {
        out.push_str(&format!(
            "| `{}` | `{}` | {} |\n",
            s.kind.as_str(),
            s.id,
            s.description
        ));
    }

    out
}

fn validate_safe_output_path(project_root: &Path, rel_out: &Path) -> Result<PathBuf, String> {
    if rel_out.is_absolute() {
        return Err(format!(
            "Path output manifest '{}' harus relatif terhadap direktori proyek",
            rel_out.display()
        ));
    }
    for comp in rel_out.components() {
        if matches!(
            comp,
            Component::ParentDir | Component::RootDir | Component::Prefix(_)
        ) {
            return Err(format!(
                "Path output manifest '{}' tidak boleh keluar dari direktori proyek",
                rel_out.display()
            ));
        }
    }
    let canonical_root = fs::canonicalize(project_root)
        .map_err(|e| format!("Gagal mengkanonikalisasi root proyek: {e}"))?;
    let target = canonical_root.join(rel_out);
    if let Some(parent) = target.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Gagal membuat direktori output '{}': {e}", parent.display()))?;
        let canonical_parent = fs::canonicalize(parent)
            .map_err(|e| format!("Gagal memverifikasi direktori output: {e}"))?;
        if !canonical_parent.starts_with(&canonical_root) {
            return Err("Direktori output keluar dari root proyek".to_string());
        }
    }
    Ok(target)
}

fn atomic_write_string(target: &Path, content: &str) -> Result<(), String> {
    let parent = target
        .parent()
        .ok_or_else(|| "Target output tidak memiliki parent directory".to_string())?;
    let file_name = target
        .file_name()
        .and_then(|s| s.to_str())
        .ok_or_else(|| "Nama file output tidak valid".to_string())?;
    let tmp_path = parent.join(format!(".{file_name}.tmp.{}", std::process::id()));
    fs::write(&tmp_path, content.as_bytes())
        .map_err(|e| format!("Gagal menulis file sementara '{}': {e}", tmp_path.display()))?;
    fs::rename(&tmp_path, target).map_err(|e| {
        let _ = fs::remove_file(&tmp_path);
        format!("Gagal memindahkan file manifest ke '{}': {e}", target.display())
    })
}

/// Ekspor `pakem-manifest.json` secara atomik di dalam `project_root`.
pub fn export_manifest_json(
    project_root: impl AsRef<Path>,
    rel_out: impl AsRef<Path>,
    pretty: bool,
) -> Result<PathBuf, String> {
    let target = validate_safe_output_path(project_root.as_ref(), rel_out.as_ref())?;
    let result = build_manifest_with_views(project_root.as_ref().join("resources/views"));
    let json = manifest_to_json(&result.manifest, pretty)
        .map_err(|e| format!("Gagal serialisasi manifest JSON: {e}"))?;
    atomic_write_string(&target, &json)?;
    Ok(target)
}

/// Ekspor `pakem-manifest.md` secara atomik di dalam `project_root`.
pub fn export_manifest_markdown(
    project_root: impl AsRef<Path>,
    rel_out: impl AsRef<Path>,
) -> Result<PathBuf, String> {
    export_manifest_with_routes(project_root, rel_out, true, false, &[])
}

/// Ekspor manifest JSON atau Markdown sambil menggabungkan route manual (`RouteDoc`)
/// dari `Router::new().get(...)` / `.post(...)` tanpa menduplikasi route hasil macro `inventory`.
pub fn export_manifest_with_routes(
    project_root: impl AsRef<Path>,
    rel_out: impl AsRef<Path>,
    is_md: bool,
    pretty: bool,
    extra_route_docs: &[crate::core::openapi::RouteDoc],
) -> Result<PathBuf, String> {
    let target = validate_safe_output_path(project_root.as_ref(), rel_out.as_ref())?;
    let result = build_manifest_with_views(project_root.as_ref().join("resources/views"));

    let mut seen: HashSet<(String, String)> = HashSet::new();
    let mut merged_routes: Vec<serde_json::Value> = Vec::new();

    for r in &result.manifest.routes {
        seen.insert((r.method.to_ascii_uppercase(), r.path.to_string()));
        merged_routes.push(serde_json::json!({
            "method": r.method,
            "path": r.path,
            "name": r.name,
            "controller": r.controller,
            "handler": r.handler,
            "auth": r.auth,
            "middleware": r.middleware,
            "request_type": r.request_type,
        }));
    }

    for doc in extra_route_docs {
        let method = doc.method.trim().to_ascii_uppercase();
        let path = doc.path.trim();
        if method.is_empty() || path.is_empty() {
            continue;
        }
        if !seen.insert((method.clone(), path.to_string())) {
            continue;
        }
        let name = doc.operation_id.as_deref().unwrap_or("");
        let controller = doc.tags.first().map(String::as_str).unwrap_or("manual");
        let handler = doc
            .operation_id
            .as_deref()
            .or(doc.summary.as_deref())
            .unwrap_or("handler");
        merged_routes.push(serde_json::json!({
            "method": method,
            "path": path,
            "name": name,
            "controller": controller,
            "handler": handler,
            "auth": "",
            "middleware": Vec::<&str>::new(),
            "request_type": Option::<&str>::None,
        }));
    }

    merged_routes.sort_by(|a, b| {
        let ka = (
            a.get("path").and_then(|v| v.as_str()).unwrap_or(""),
            a.get("method").and_then(|v| v.as_str()).unwrap_or(""),
            a.get("controller").and_then(|v| v.as_str()).unwrap_or(""),
            a.get("handler").and_then(|v| v.as_str()).unwrap_or(""),
        );
        let kb = (
            b.get("path").and_then(|v| v.as_str()).unwrap_or(""),
            b.get("method").and_then(|v| v.as_str()).unwrap_or(""),
            b.get("controller").and_then(|v| v.as_str()).unwrap_or(""),
            b.get("handler").and_then(|v| v.as_str()).unwrap_or(""),
        );
        ka.cmp(&kb)
    });

    if is_md {
        let mut md = manifest_to_markdown(&result.manifest);
        if !extra_route_docs.is_empty() && result.manifest.routes.is_empty() {
            md.push_str("\n## Manual Routes (`RouteDoc`)\n\n");
            for r in &merged_routes {
                let m = r.get("method").and_then(|v| v.as_str()).unwrap_or("");
                let p = r.get("path").and_then(|v| v.as_str()).unwrap_or("");
                let h = r.get("handler").and_then(|v| v.as_str()).unwrap_or("");
                md.push_str(&format!("- `{m}` `{p}` — `{h}`\n"));
            }
        }
        atomic_write_string(&target, &md)?;
    } else {
        let payload = serde_json::json!({
            "kind": result.manifest.kind,
            "schema_version": result.manifest.schema_version,
            "pakem_version": result.manifest.pakem_version,
            "routes": merged_routes,
            "requests": result.manifest.requests,
            "slots": result.manifest.slots,
        });
        let json = if pretty {
            serde_json::to_string_pretty(&payload)
        } else {
            serde_json::to_string(&payload)
        }
        .map_err(|e| format!("Gagal serialisasi manifest JSON: {e}"))?;
        atomic_write_string(&target, &json)?;
    }
    Ok(target)
}

/// Handler HTTP dev-only untuk `/_pakem/manifest`. Tidak dikompilasi pada `--release`.
#[cfg(debug_assertions)]
pub async fn dev_manifest_handler() -> axum::response::Response {
    use axum::http::{StatusCode, header};
    use axum::response::IntoResponse;

    let result = build_manifest();
    match manifest_to_json(&result.manifest, false) {
        Ok(json) => (
            StatusCode::OK,
            [(header::CONTENT_TYPE, "application/json")],
            json,
        )
            .into_response(),
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("Manifest error: {e}"),
        )
            .into_response(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn determinism_shuffled_inputs_produce_identical_json() {
        static FIELDS_A: [InputMeta; 1] = [InputMeta {
            name: "title",
            ty: InputType::Str,
            required: true,
            rules: "required|min:3",
            label: "Judul",
            description: "",
        }];

        let e1 = ManifestEntry::Route {
            method: "GET",
            path: "/posts",
            name: "posts.index",
            controller: "PostController",
            handler: "index",
            auth: "public",
            middleware: &[],
            request_type: None,
        };
        let e2 = ManifestEntry::Route {
            method: "POST",
            path: "/posts",
            name: "posts.store",
            controller: "PostController",
            handler: "store",
            auth: "posts.create",
            middleware: &["auth"],
            request_type: Some("StorePostRequest"),
        };
        let e3 = ManifestEntry::Request {
            type_name: "StorePostRequest",
            model: Some("Post"),
            fields: &FIELDS_A,
        };
        let e4 = ManifestEntry::Slot(SlotMeta {
            id: "composer::nav",
            kind: SlotKind::ViewComposer,
            description: "layouts.*",
            example: "",
            inputs: &[],
        });

        let res_a = build_manifest_from_entries(&[e1, e2, e3, e4]);
        let res_b = build_manifest_from_entries(&[e4, e2, e1, e3]);

        let json_a = manifest_to_json(&res_a.manifest, false).expect("json a");
        let json_b = manifest_to_json(&res_b.manifest, false).expect("json b");
        assert_eq!(json_a, json_b);
        assert!(!res_a.diagnostics.has_errors());
    }

    #[test]
    fn integrity_checks_emit_man_e001_man_e002_and_man_w002() {
        let r1 = ManifestEntry::Route {
            method: "GET",
            path: "/posts",
            name: "posts.a",
            controller: "A",
            handler: "a",
            auth: "public",
            middleware: &[],
            request_type: None,
        };
        let r2 = ManifestEntry::Route {
            method: "GET",
            path: "/posts",
            name: "posts.b",
            controller: "B",
            handler: "b",
            auth: "public",
            middleware: &[],
            request_type: None,
        };
        let r_unauth_post = ManifestEntry::Route {
            method: "POST",
            path: "/posts",
            name: "posts.store",
            controller: "B",
            handler: "store",
            auth: "",
            middleware: &[],
            request_type: None,
        };
        let s1 = ManifestEntry::Slot(SlotMeta {
            id: "flow.notify",
            kind: SlotKind::Action,
            description: "d1",
            example: "",
            inputs: &[],
        });
        let s2 = ManifestEntry::Slot(SlotMeta {
            id: "flow.notify",
            kind: SlotKind::Action,
            description: "d2",
            example: "",
            inputs: &[],
        });

        let res = build_manifest_from_entries(&[r1, r2, r_unauth_post, s1, s2]);
        assert!(res.diagnostics.has_errors());
        let formatted = res.diagnostics.format_all(&res.table);
        assert!(formatted.contains("MAN-E001"), "got: {formatted}");
        assert!(formatted.contains("MAN-E002"), "got: {formatted}");
        assert!(formatted.contains("MAN-W002"), "got: {formatted}");
    }

    #[test]
    fn build_manifest_with_views_registers_discovered_blade_components() {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("pakem_manifest_views_{nanos}"));
        let comps_dir = dir.join("components");
        fs::create_dir_all(&comps_dir).unwrap();
        fs::write(
            comps_dir.join("card.blade.rs"),
            "@props(['title'])\n<div><h1>{{ $title }}</h1><header>{!! $slot_header !!}</header>{!! $slot !!}</div>",
        )
        .unwrap();

        let res = build_manifest_with_views(&dir);
        let card = res
            .manifest
            .slots
            .iter()
            .find(|s| s.kind == SlotKind::Component && s.id == "component.card")
            .expect("component.card must be registered");
        assert!(card.inputs.iter().any(|i| i.name == "title" && i.required));
        assert!(card.inputs.iter().any(|i| i.name == "slot:header"));
        assert!(card.inputs.iter().any(|i| i.name == "slot:default"));

        let _ = fs::remove_dir_all(&dir);
    }
}
