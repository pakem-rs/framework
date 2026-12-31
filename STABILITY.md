# 🛡️ Kebijakan Stabilitas Modul, MSRV & API Publik Pakem (`STABILITY.md`)

> 🌐 **Summary (English):** This document defines Pakem Framework's stability tiers (`Stable`, `Beta`, `Experimental`), Minimum Supported Rust Version (**MSRV: Rust `1.85`**, `edition = "2024"`), deprecation policy, and third-party re-export guarantees for `pakem` **1.x** (`v1.17.0`).

---

## 1. Tingkat Stabilitas Modul (`Stable` / `Beta` / `Experimental`)

| Tingkat (*Tier*) | Jaminan SemVer | Arti untuk Aplikasi Produksi (On-Premise & Cloud) |
| :--- | :--- | :--- |
| **Stable** | Breaking change hanya di versi major (`2.0`) | Aman untuk sistem produksi; penghapusan API didahului peringatan `#[deprecated]` minimal 1 versi minor sebelumnya |
| **Beta** | API dapat disesuaikan di versi minor (`1.x`) dengan catatan migrasi | Layak pakai dengan versi tersemat (`=1.17.0`); sedang aktif diuji pada aplikasi nyata (*dogfooding*) |
| **Experimental** | Dapat berubah atau dihapus tanpa pemberitahuan panjang | Hanya lewat feature flag opt-in; **tidak disarankan** untuk data produksi kritis |

### Matriks Klasifikasi Modul (`pakem v1.17.0`)

| Modul / Komponen | Tingkat | Catatan Operasional |
| :--- | :--- | :--- |
| `pakem::core::router`, `request`, `response`, `http` | **Stable** | Jalur utama routing, Unified `Request`, `PakemResult`, `request_id`, `health` |
| `pakem::config`, loader `.env` | **Stable** | Konfigurasi aplikasi, database (`DB_*` / `DATABASE_URL`), auth, cors, storage |
| `pakem-orm` core (`DatabaseKind`: SQLite, PostgreSQL, MySQL) | **Stable** | Query builder, transaksi, `DB::raw`, `Row` getter bertipe |
| `pakem-blade` core rendering & `@asset` / `pakem::assets` | **Stable** | Pure Native Blade, Arena AST slots, manifest aset hash-busted |
| `canting new`, `canting manifest`, `canting doctor` | **Stable** | Scaffolding starter & kontrak `pakem-app-manifest` (`schema_version = 1`) |
| `pakem-orm` dialek **MSSQL / Tiberius** | **Beta** | Aktif dipakai di integrasi SIMRS (`pk-apotik`); dipromosikan ke **Stable** setelah berjalan penuh di produksi |
| `pakem::storage` / `PakemMultipart` (`upload`) | **Beta** | Penyimpanan lokal & S3; batas ukuran & validasi magic-bytes diperketat di P3 |
| `pakem::core::auth` / `strict-auth` | **Beta** | Dual auth (Session Cookie + JWT), RBAC, rate-limiter |
| `pakem::testing` / `testing_client` (`TestApp`, `TestClient`) | **Beta** | Khusus `[dev-dependencies]` & test; **dilarang** di `[dependencies]` produksi |
| `pakem::core::monitor` / `telescope` / `/health/ready` | **Beta** | Observabilitas, slow-query log, dan readiness check |
| `pakem::core::wasm` (`wasmi`) | **Experimental** | Plugin sandbox opt-in (`feature = "wasm"`) |
| `pakem::tinker` (`rustyline`) | **Experimental** | REPL CLI interaktif |
| `pakem-live` (`pakem::core::live`) | **Experimental** | Reactive Server-Driven UI |
| `pakem::core::queue` & `scheduler` | **Experimental** | Pekerjaan latar belakang & cron (`feature = "scheduler"`) |
| `indonesian-script` (`.is`) | **Experimental** | DSL backend bahasa Indonesia opt-in (`feature = "script"`) |
| `any-fallback` (`pakem-orm`) | **Experimental** | **Terdeprekasi** — hanya fallback legacy; gunakan backend `DatabaseKind` native |

---

## 2. MSRV (Minimum Supported Rust Version) & Aturan Deprekasi

- **MSRV Resmi**: **Rust `1.85`** (`edition = "2024"`) untuk seluruh crate inti (`pakem`, `pakem-orm`, `pakem-derive`).
- Menaikkan MSRV memerlukan minimal kenaikan versi **minor** (`1.x.0`) dan wajib dicatat di `CHANGELOG.md`.
- API atau feature yang tidak lagi direkomendasikan wajib diberi atribut `#[deprecated(since = "...", note = "...")]` dan tetap dipertahankan (opt-in) hingga versi major berikutnya (`2.0`).
- Feature `testing` wajib tetap terisolasi dan **tidak boleh** dimasukkan ke `default`, `api`, `fullstack`, maupun `all`.

---

## 3. Kebijakan Macro Internal & Re-Export Pihak Ketiga

### A. Macro Internal (`#[doc(hidden)]`)
- Seluruh macro pembantu internal (seperti `__pakem_if_sqlite!`, `__pakem_if_postgres!`, `__pakem_if_pg_fast!`, `__pakem_if_mysql!`, `__pakem_if_any_fallback!`, `__pakem_if_not_any_fallback!`) dan modul `pakem::__private` ditandai `#[doc(hidden)]` agar tidak tampil sebagai API publik dan dapat berubah di versi patch/minor tanpa mematahkan kontrak SemVer.

### B. Re-Export Pihak Ketiga (`pub use`)
`pakem` mengekspor ulang beberapa crate pihak ketiga di `pakem::prelude` dan `pakem::__private` demi kenyamanan pengembang (`axum`, `sqlx`, `serde_json`, `pakem_orm`, `pakem_derive`):
- Re-export yang sudah ada di `1.x` **tidak dihapus** di `1.x` agar kompatibilitas mundur tetap terjaga.
- Pembaruan versi major pada dependensi pihak ketiga tersebut (misal `axum` atau `sqlx`) dapat memerlukan kenaikan versi major Pakem (`2.0`).
- Untuk fitur dan modul baru, Pakem mengutamakan **wrapper milik Pakem sendiri** (seperti `PakemResult`, `DatabasePool`, `Row`, `Ctx`) alih-alih mengekspos tipe crate pihak ketiga secara langsung.

---

## 4. Kebijakan Ritme Rilis (`Release Cadence`)

Agar nomor versi tidak melompat terlalu cepat dan setiap rilis benar-benar matang (*pakem*) di lapangan, ekosistem Pakem mengikuti ritme berikut:

1. **Disiplin Baseline `1.x` & `0.x`**:
   - Crate yang sudah memasuki `1.x` (seperti `pakem v1.17.0`, `pakem-blade v1.6.0`, `pakem-derive v1.7.0`, `canting v1.11.1`) **tidak boleh di-*downgrade* atau di-*yank*** kembali ke `0.x`.
   - Crate fondasi yang masih berkembang (seperti `pakem-orm v0.9.x`) dan crate baru tetap dimulai dari `0.x` sampai kontrak API lintas dialek/fitur lolos *dogfooding* produksi.
2. **Batching & Kapan Bump Versi**:
   - **Jangan bump versi untuk setiap commit atau PR kecil.** Uji lebih dulu di aplikasi nyata memakai `[patch.crates-io]` (panduan di [CONTRIBUTING.md](./CONTRIBUTING.md)).
   - **PATCH (`x.y.Z`)**: Perbaikan bug terisolasi, keamanan, atau penyesuaian kecil tanpa mengubah kontrak API.
   - **MINOR (`x.Y.0`)**: Kumpulan fitur/penyempurnaan dalam **1 milestone** yang sudah teruji di aplikasi nyata.
   - **MAJOR (`X.0.0`)**: *Breaking change* pada API publik `Stable` (pada lini `0.x`, *breaking change* diperbolehkan di minor dengan catatan migrasi jelas di `CHANGELOG.md`).
3. **Urutan Rilis Wajib**:
   1. Pastikan perubahan lolos test lokal (`cargo test`) dan *dogfooding* di aplikasi nyata via `[patch.crates-io]`.
   2. Perbarui `CHANGELOG.md` crate terkait terlebih dahulu, lalu bump `Cargo.toml`.
   3. **Publish crate dependensi ke `crates.io` lebih dulu** (`pakem-derive`, `pakem-blade`, `pakem-orm`) sebelum `git push` commit bump di `framework` agar workflow CI tidak gagal mencari versi baru.
   4. Buat commit, tag beranotasi, push ke GitHub, buat GitHub Release, lalu publish `pakem`.
4. **Sinkronisasi Dokumentasi Ringan**:
   - `README.md` dan portal dokumentasi diutamakan memakai badge dinamis `crates.io` atau merujuk lini (`1.x` / `0.x`) agar tidak membebani sinkronisasi lintas repo pada setiap bump patch.
