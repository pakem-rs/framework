## Pakem Phase 10b Skill Routing

- Gunakan skill `pakem-phase10b` untuk semua tugas Phase 10b.
- Baca `SKILL.md` lalu HANYA 1 file di `references/wave-<N>-*.md` sesuai wave yang diminta.
- Jangan jalankan `cargo test --workspace --all-features` sebelum wave selesai; pakai scoped `-p <crate>`.

## Pakem Five Cores Skill Routing

- Gunakan skill `pakem-five-cores` untuk semua pekerjaan Diagnostic, Analyzer 3-color DFS, Manifest SlotMeta, Arena AST Component Slot, dan `pakem::flow`.
- Urutan: Langkah 0, 1, 2, 3A, 3B, 4, lalu 5 (opsional). Baca `.agents/skills/pakem-five-cores/SKILL.md` (tabel kontrak dan graf dependensi ada di sana), lalu muat HANYA 1 file `references/0N-*.md` sesuai langkah aktif.
- Kerjakan Langkah 0 lebih dulu dan reuse keputusan crate induk H. Jangan memutuskan ulang di langkah lain.
- `pakem-blade` tidak boleh meng-impor `pakem`. Tipe yang dipakai keduanya ditaruh di crate H.
- Wajib jalankan grep simbol lokal sebelum edit karena struktur hasil Phase 10b Waves 1-4 bisa berbeda antar crate.
- Jalankan verifikasi scoped (`cargo check/clippy/test -p <crate>`) dan `cargo tree` selama iterasi; hindari `--workspace --all-features` sampai langkah selesai.
- Akhiri tiap langkah dengan laporan dan berhenti. Jangan mulai langkah berikutnya sebelum diminta.
- Jangan menambahkan crate DSL runtime eksternal untuk `.zl`; semua pola diimplementasikan native di workspace Pakem.

## Pakem Phase 11 Skill Routing

- Gunakan skill `pakem-phase11-cleanup-doctor-mcp` untuk audit prapengerjaan, bersih-bersih teknis, `canting doctor`, dan `canting mcp`.
- Baca `.agents/skills/pakem-phase11-cleanup-doctor-mcp/SKILL.md` lalu muat HANYA 1 file di `references/0N-*.md` sesuai langkah yang diminta.
- `canting doctor` dan `canting mcp` wajib read-only; dilarang menambah tool MCP yang menulis atau mengeksekusi `.flow`.
- Jangan bundel folder skill ini ke dalam template starter `canting new`.

## Pakem Phase 12 Skill Routing

- Gunakan skill `pakem-phase12-testing-assets-observability` untuk `pakem::testing` (4A/4B), aset hash-busted & `compat.toml` (5A/5B), dan observabilitas produksi (6A/6B).
- Baca `SKILL.md` lalu muat HANYA 1 file di `references/0N-*.md` sesuai langkah yang diminta.
- Wajib pisahkan `kind`: `pakem-app-manifest`, `pakem-doctor-report`, `pakem-asset-manifest`, dan `pakem-compat-matrix`.
- Jangan aktifkan feature `testing` di `default`/`fullstack`/`all`, jangan bocorkan SQL bind value atau DSN, dan jangan bundel skill ini ke `canting new`.

## Pakem Atomic & Fluent Routing

- Gunakan skill `pakem-atomic-and-fluent` untuk core `pakem::fluent` (`PakemData` v0.1 + alias `JsonValue`, `JsonMap`, `JsonArray`, `JsonContract`, `json_merge`) dan standar modul `src/modules/<fitur>/{mod.rs,dto.rs,controller.rs,service.rs}`.
- Pilih **Metode A (Typed DTO)** sebagai jalur utama, atau **Metode B (`PakemData`)** untuk payload dinamis. Gunakan `raw_array()` / `raw_chunks()` untuk array besar agar zero-copy.
- Wajib komentar rustdoc (`///`) dwibahasa (Indonesia ramah + English) pada setiap DTO dan fungsi publik; wajib zero `.unwrap()` dan zero breaking change pada `1.x`.
