# 🤝 Panduan Kontribusi Pakem Framework (`CONTRIBUTING.md`)

> 🌐 **English Summary:** Welcome! Pakem Framework is built in Pekalongan for Indonesia and Southeast Asia developers. This guide explains branch/PR workflow, local verification, and strict data-privacy rules.

---

## 1. Selamat Datang Kontributor Indonesia & Asia Tenggara

Kami sangat terbuka untuk kontribusi dari developer di Indonesia dan Asia Tenggara—baik perbaikan bug, peningkatan ergonomi `pakem-orm`/`pakem-blade`/`canting`, penambahan contoh migrasi on-premise, maupun perbaikan dokumentasi Bahasa Indonesia & Inggris.

- Gunakan bahasa yang santun, ringkas, dan jelas pada Issue maupun Pull Request (Bahasa Indonesia atau English).
- Sebelum mengubah API publik, baca [STABILITY.md](./STABILITY.md) untuk memahami kontrak tier **Stable**, **Beta**, dan **Experimental** serta MSRV **Rust `1.85`** (`edition = "2024"`).

---

## 2. Alur Branch, Commit & Pull Request

1. **Fork & Branch**: Buat branch baru dari `main` dengan nama deskriptif, misalnya:
   - `fix/orm-mssql-date-bind`
   - `feat/blade-asset-helper`
   - `docs/id-quickstart`
2. **Uji Lokal Wajib Sebelum PR**:
   - Jalankan check & unit test terlingkup sesuai crate yang disentuh:
     ```bash
     cargo check --offline --manifest-path framework/Cargo.toml --no-default-features --features "blade,sqlite"
     cargo test --offline --manifest-path framework/Cargo.toml --no-default-features --features "blade,sqlite"
     cargo check --offline --manifest-path canting/Cargo.toml
     ```
   - Jika proyek memakai CLI `canting`, jalankan `canting doctor --strict` untuk memastikan tidak ada regresi konfigurasi atau fitur terlarang.
3. **Changelog & Versi Independen**:
   - Setiap crate (`framework`, `pakem-orm`, `pakem-derive`, `pakem-blade`, `canting`, `pakem-live`, `indonesia-script`) memiliki `CHANGELOG.md` dan siklus SemVer masing-masing. Catat perubahan signifikan pada `CHANGELOG.md` crate terkait.

---

## 3. Larangan Keras Privasi & Data Sensitif

**DILARANG KERAS** meng-commit ke repositori publik:
- File `.env`, kredensial database, API key, token, atau sertifikat (`.pem`, `.key`, `.pfx`).
- Dump database produksi (`.sql`, `.dump`, `.bak`), log transaksi nyata, atau isi folder `storage/`.
- **Data sensitif Rumah Sakit / Fasyankes** (RM, NIK, nama pasien, data resep/apotik) maupun **data anggota/nasabah Koperasi atau keuangan**.
- Gunakan selalu data dummy (`Model::factory()` / `Faker`) atau nilai sintetis yang sudah dianonimkan untuk test, screenshot, dan contoh dokumentasi.

Lihat [SECURITY.md](./SECURITY.md) untuk pelaporan kerentanan secara privat.
