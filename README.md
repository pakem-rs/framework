# 🎨 Pakem Framework (`pakem`)

<p align="center">
  <img src="https://raw.githubusercontent.com/pakem-rs/pakem/1.x/resources/images/logo.svg" alt="Pakem Framework Logo" width="140">
</p>

<p align="center">
  <strong>Konvensi Sederhana · Kecepatan Native Rust · Aman untuk Era AI</strong><br>
  <em>Full-stack, on-premise-ready web framework for Rust (MSRV 1.85 · Edition 2024).</em>
</p>

<p align="center">
  <a href="https://crates.io/crates/pakem"><img src="https://img.shields.io/crates/v/pakem.svg" alt="Crates.io Version"></a>
  <a href="https://docs.rs/pakem"><img src="https://img.shields.io/docsrs/pakem.svg" alt="Docs.rs"></a>
  <a href="https://crates.io/crates/canting"><img src="https://img.shields.io/badge/CLI-canting%20v1.11.1-ec4899.svg" alt="Canting CLI"></a>
  <a href="./STABILITY.md"><img src="https://img.shields.io/badge/MSRV-Rust%201.85-DEA584.svg" alt="MSRV Rust 1.85"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/License-MIT-10B981.svg" alt="License"></a>
</p>

> **English Summary:** **Pakem** is a native Rust full-stack web framework built on **Tokio** and **Axum 0.8** (**MSRV: Rust `1.85`**, `edition = "2024"`) for on-premise and cloud workloads. Full guides and tutorials live at **[pakem.my.id](https://pakem.my.id/)** (Bahasa Indonesia) and **[pakem.my.id/en/](https://pakem.my.id/en/)** (English).

---

## 📖 Dokumentasi & Pembelajaran

Seluruh panduan fitur (Routing, Unified `Request`, `PakemModel` ORM, `pakem-blade`, Auth/RBAC, `pakem::storage`, WebSocket, WASM, Indonesian Script, serta Panduan On-Premise & Showcase Nyata) kini dipusatkan di portal dokumentasi resmi:

- 🇮🇩 **Portal Dokumentasi Utama:** **[https://pakem.my.id](https://pakem.my.id)**
- 🌐 **English Documentation:** **[https://pakem.my.id/en/](https://pakem.my.id/en/)**
- 📚 **Referensi API Rust:** **[https://docs.rs/pakem](https://docs.rs/pakem)**
- 📦 **Starter Skeleton:** **[pakem-rs/pakem](https://github.com/pakem-rs/pakem)**

### Quick Start

```bash
cargo install canting
canting new toko_online
cd toko_online && canting serve
```

Aplikasi berjalan di **`http://127.0.0.1:8000`**. Untuk konfigurasi `.env`, database (`SQLite`, `PostgreSQL`, `MySQL`, `MSSQL`), dan tutorial lengkap, ikuti [Modul 01 di pakem.my.id](https://pakem.my.id/01_instalasi_dan_persyaratan).

---

## 🛡️ Status Stabilitas & Kompatibilitas (`v1.17.0`)

- **MSRV Resmi:** **Rust `1.85`** (`edition = "2024"`) pada seluruh crate inti (`pakem`, `pakem-orm`, `pakem-derive`, `pakem-blade`, `canting`, `indonesian-script`).
- **Ringkasan Tier Modul** (detail lengkap di [STABILITY.md](./STABILITY.md)):
  - **Stable:** `pakem::core::{router, request, response, http}`, `pakem::config`, `pakem-orm` core (`SQLite`, `PostgreSQL`, `MySQL`), `pakem-blade` & `pakem::assets`, `canting` (`new`, `manifest`, `doctor`).
  - **Beta:** `pakem-orm` dialek **MSSQL / Tiberius**, `pakem::storage` / `PakemMultipart`, `pakem::core::auth`, `pakem::testing` (khusus `[dev-dependencies]`), `pakem::core::monitor`.
  - **Experimental:** `pakem::core::wasm`, `pakem::tinker`, `pakem-live`, `pakem::core::queue` & `scheduler`, `indonesian-script`, serta `any-fallback` (_deprecated_).
- **Matriks Kompatibilitas:** Lihat [compat.toml](./compat.toml) (lini rilis `1.17`).

---

## 🧑‍💻 Cara Pengembangan Lokal

Letakkan seluruh repositori ekosistem Pakem dalam satu folder induk bersama berkas `.cargo/config.toml` di root induk tersebut:

```text
pakem-workspace/
├── .cargo/
│   └── config.toml      ← [patch.crates-io] mengarah ke folder lokal
├── framework/           ← Core crate (`pakem`)
├── pakem-orm/           ← Standalone multi-dialect async ORM
├── pakem-derive/        ← Procedural macros (`PakemModel`, `#[controller]`, `#[request]`)
├── pakem-blade/         ← Pure Native Blade template engine
├── pakem-live/          ← Server-driven reactive UI
├── indonesia-script/    ← Indonesian Script (.is) compiler
├── canting/             ← CLI toolchain (`canting`)
└── pakem/               ← Starter kit aplikasi
```

Contoh `.cargo/config.toml`:

```toml
[patch.crates-io]
pakem             = { path = "framework" }
pakem-orm         = { path = "pakem-orm" }
pakem-derive      = { path = "pakem-derive" }
pakem-blade       = { path = "pakem-blade" }
pakem-live        = { path = "pakem-live" }
indonesian-script = { path = "indonesia-script" }
```

Dengan konfigurasi ini, `cargo check`, `cargo test`, dan `cargo run` di setiap crate otomatis memakai kode sumber lokal tanpa mengubah `Cargo.toml` masing-masing.

---

## 🧪 Menjalankan Pengujian (Testing)

Gunakan perintah scoped per crate/fitur saat pengembangan lokal:

```bash
# Check & unit test inti framework (blade + sqlite + storage)
cargo check --offline --manifest-path framework/Cargo.toml --no-default-features --features "blade,sqlite,storage"
cargo test --offline --manifest-path framework/Cargo.toml --no-default-features --features "blade,sqlite,storage,testing" --lib

# Check CLI canting & audit read-only proyek
cargo check --offline --manifest-path canting/Cargo.toml
canting doctor --strict
```

---

## 🤝 Panduan Kontribusi & Keamanan

Kontributor dari Indonesia, Asia Tenggara, maupun komunitas global dipersilakan berkontribusi melalui Issue dan Pull Request dengan membaca pedoman berikut:

- 🤝 **[CONTRIBUTING.md](./CONTRIBUTING.md)** — Alur branch/PR, uji lokal wajib, aturan CHANGELOG independen, serta **larangan keras commit `.env`, dump DB, dan data sensitif rumah sakit/koperasi**.
- 🔐 **[SECURITY.md](./SECURITY.md)** — Pelaporan kerentanan secara privat (_GitHub Security Advisories_), gerbang `cargo audit` / `cargo deny`, dan isolasi fitur `testing`.

---

## 📜 Indeks Dokumen Repositori

- 🤖 **[AGENTS.md](./AGENTS.md)** — Standar penulisan kode kanonik Pakem (`Request`, `PakemResult`, `PakemModel`) untuk developer & AI Agent.
- 🛡️ **[STABILITY.md](./STABILITY.md)** — Kebijakan tier stabilitas modul, MSRV, dan aturan deprekasi.
- 🔐 **[SECURITY.md](./SECURITY.md)** — Kebijakan keamanan dan audit dependensi.
- 🤝 **[CONTRIBUTING.md](./CONTRIBUTING.md)** — Panduan kontributor & aturan privasi data.
- 🧩 **[compat.toml](./compat.toml)** — Matriks kompatibilitas versi crate lini `1.12`.
- 📝 **[CHANGELOG.md](./CHANGELOG.md)** — Catatan riwayat rilis framework.

---

## 📄 Lisensi

Pakem Framework dirilis di bawah lisensi terbuka **[MIT](LICENSE)**.
