# 🤖 Pakem Framework — Developer & AI Agent Guidelines

> **Visi Inti Pakem Framework:**  
> _"Productivity · Performance · Safety · Simplicity — Crafted with Canting Precision, Built Native in Rust. Menenun mahakarya perangkat lunak modern dengan ketelitian canting dan konvensi pakem berkecepatan native Rust."_

Dokumen ini adalah pedoman mutlak (**Rules & Standards**) bagi seluruh AI Agent (Antigravity, Cursor, Copilot, dsb.) dan developer manusia yang menulis, memperbarui, atau melakukan porting kode pada proyek Pakem Framework (`pakem-rs`).

> **Aturan Agen AI:** Gunakan API kanonik Rust milik Pakem secara langsung (`Request`, `PakemResult`, `PakemModel`, `canting doctor`, `canting manifest --context`); jangan mengasumsikan konvensi PHP/MVC atau menghasilkan pola yang tidak terverifikasi.

---

## 🏛️ 1. Prinsip Utama Desain Kode

1. **Productivity & Clarity**: Sintaks harus ekspresif, ringkas, bersih (_human-readable_), dan deklaratif. Hindari kode bertele-tele (_boilerplate_) yang menghambat kecepatan berpikir developer.
2. **Rust Raw Speed & Safety**: Menggunakan Tokio async runtime, Axum engine, dan zero-cost abstractions tanpa Garbage Collector.
3. **Convention over Configuration (Pakem)**: Menghadirkan _Batteries-Included Framework_ di mana ORM, Blade view, autentikasi, router, WebSocket, scheduler, dan queue sudah terintegrasi secara harmonis.
4. **Canting CLI Toolchain**: CLI `canting` mempermudah seluruh kebutuhan scaffolding, migrasi, diagnostik (`doctor`), dan konteks AI (`manifest --context`).

---

## 🎮 2. Rules untuk Controller (`src/app/controllers/`)

### A. Wajib Menggunakan Unified `Request` Bundle

- **DILARANG KERAS** menggunakan puluhan extractor mentah Axum (`State(state)`, `Path(id)`, `Query(q)`, `Session(s)`, `CsrfToken`, dsb.) pada controller aplikasi.
- **WAJIB** menggunakan satu parameter tunggal: `req: Request` (dari `pakem::prelude::*`).

### B. Standardisasi Return Type

- **Controller Halaman Web (HTML View) & RESTful API (JSON)**:
  - **WAJIB** mengembalikan `PakemResult` (alias untuk `Result<Response, AppError>`) agar operator `?` dapat digunakan langsung di seluruh handler.
  - **WAJIB** merender view menggunakan `req.view("nama.view").with("kunci", nilai)...render().await` (tanpa argumen `req`).
  - Contoh:

    ```rust
    pub async fn index(req: Request) -> PakemResult {
        let user = req.user_or_fail()?;
        let users = User::query(req.db()).with("posts").get().await?;

        // Bersih, elegan, tanpa argumen di .render()
        req.view("dashboard.index")
            .with("title", "Dashboard — Pakem")
            .with("user", user)
            .with("users", users)
            .render()
            .await
    }
    ```

- **Controller RESTful API (JSON)**:
  - **WAJIB** mengembalikan `PakemResult` dan memanfaatkan shortcut helper response bawaan `Request`:
    - `req.ok(data)` ➔ HTTP 200 `{ "success": true, "data": ... }`
    - `req.success(data, "Pesan sukses")` ➔ HTTP 200 `{ "success": true, "message": "...", "data": ... }`
    - `req.created_with(data, "Pesan dibuat")` ➔ HTTP 201 `{ "success": true, "message": "...", "data": ... }`
    - `req.paginate(paginator)` ➔ HTTP 200 dengan metadata paginasi lengkap
    - `req.not_found("Pesan error")` ➔ HTTP 404
    - `req.bad_request("Pesan error")` ➔ HTTP 400
    - `req.unauthorized("Pesan error")` ➔ HTTP 401
  - Contoh:
    ```rust
    pub async fn api_index(req: Request) -> PakemResult {
        let (page, per_page) = req.pagination();
        let paginator = Contact::paginate(req.db(), page, per_page).await?;
        req.paginate(paginator)
    }
    ```

### C. Validasi Input Otomatis

- Form Web: Gunakan `ValidatedForm<T>`. Jika validasi gagal, engine Pakem otomatis me-redirect balik dengan flash error dan input lama (_old input_).
- REST API: Gunakan `ValidatedJson<T>`. Jika validasi gagal, engine otomatis mengembalikan HTTP 422 Unprocessable Entity berformat JSON.

### D. Akses Data Kontekstual via `Request`

- Akses Database: `req.db()` atau `req.db_arc()`.
- Akses User Login: `req.user_or_fail()?` (mengembalikan 401 bila belum login) atau `req.user` / `req.user()` (`Option`).
- Akses Path ID: `let id = req.id_or_fail()?;`.
- Akses Query Param: `let search = req.query_val("search");`.
- Akses Paginasi: `let (page, per_page) = req.pagination();`.
- Akses Storage: `req.storage()`.
- Akses Mailer: `req.mail()`.
- Redirect Fluen: `req.redirect("/dashboard").with_success("Sukses!").go().await` (tanpa argumen).
- Upload Gambar/File: `form.store_image(req.storage(), "avatar", "avatars", 2, Some((300, 300))).await` (tanpa `&`).

---

## 🗄️ 3. Rules untuk Model & ORM (`src/app/models/`) — PakemModel-First

> **Kebijakan Utama Akses Data (PakemModel vs Query Builder):**
>
> 1. **Selalu utamakan `PakemModel`** sebagai standar utama pembuatan CRUD, starter, dan aplikasi bisnis agar kode ekspresif, aman, dan mudah dirawat.
> 2. **Gunakan Query Builder (`DB::table("...")` / `NativeQueryBuilder`)** hanya jika membutuhkan **kecepatan super** (zero-overhead / bulk analytical queries) atau query SQL kustom yang kompleks.

1. **Macro Derivation**:
   Setiap entitas model **WAJIB** menambahkan derive:
   ```rust
   #[derive(Debug, Serialize, Deserialize, Clone, Default, PakemModel)]
   #[table("nama_tabel")]
   pub struct User {
       pub id: i64,
       pub name: String,
       pub email: String,
       pub created_at: Option<String>,
       pub updated_at: Option<String>,
       pub deleted_at: Option<String>,
   }
   ```
2. **Fluent Query Builder**:
   Gunakan query builder deklaratif milik Pakem:
   ```rust
   let active_users = User::query(req.db())
       .where_eq("is_active", true)
       .where_gt("age", 18)
       .order_by("name", "ASC")
       .limit(10)
       .get()
       .await?;
   ```
3. **One-Line Relationships**:
   Definisikan relasi antar model secara deklaratif dalam 1 baris:

   ```rust
   // Di dalam model User
   has_many!(Post, "user_id");
   has_one!(Profile, "user_id");
   belongs_to_many!(Role, "user_roles", "user_id", "role_id");

   // Di dalam model Post
   belongs_to!(User, "user_id");
   ```

4. **Cegah Masalah N+1 Query**:
   Selalu gunakan eager loading `.with("relation_name")` saat mengambil data relasi untuk koleksi:
   ```rust
   let posts = Post::query(req.db()).with("user").get().await?;
   ```
5. **Model Factory & Faker (Testing & Seeding)**:
   Gunakan Model Factory (`canting make:factory <Model>Factory`) untuk keperluan seeding data dan unit testing. Manfaatkan generator `Faker` untuk membangkitkan data realistis Indonesia (nama, telepon, email, alamat, rupiah) dengan method chaining yang fluen:

   ```rust
   User::factory().count(50).state(|u| u.is_active = true).create(req.db()).await?;
   ```

6. **Pola Standar Pembuatan CRUD Lengkap (`PakemModel` + Controller + View)**:
   Saat AI atau developer membuat fitur CRUD baru (baik di proyek baru/starter maupun modul baru), ikuti pola baku berikut:
   - **Model (`PakemModel`)**: Definisikan struct dengan `#[derive(Debug, Serialize, Deserialize, Clone, Default, PakemModel)]` dan `#[table("...")]` (`FromRow` sudah otomatis di-generate oleh `PakemModel`).
   - **Controller (`req: Request -> PakemResult`)**:
     - `index`: `let items = Item::query(req.db()).order_by("id", "DESC").get().await?;` lalu `req.view("items.index").with("items", items).render().await`.
     - `store`: Validasi input (atau `PakemMultipart` jika ada upload gambar dengan `form.store_image(req.storage(), "image", "items", 2, None).await`), simpan dengan `Item::create(req.db(), item).await?`, lalu `req.redirect("/items").with_success("Berhasil disimpan!").go().await`.
     - `update`: Ambil `let id = req.id_or_fail()?;`, cari dengan `let mut item = Item::find(req.db(), id).await?.or_404("Item")?;`, perbarui field, `item.save(req.db()).await?;`, lalu `req.redirect("/items").with_success("Berhasil diperbarui!").go().await`.
     - `destroy`: Cari dengan `let item = Item::find(req.db(), id).await?.or_404("Item")?;`, hapus via `item.delete(req.db()).await?;`, lalu `req.redirect("/items").with_success("Berhasil dihapus!").go().await`.
   - **View (`.blade.rs`)**: Gunakan sintaks bersih tanpa `$` (`@foreach(items as item)`, `{{ item.name }}`), form `POST` wajib `@csrf`, dan `@method('PUT')`/`@method('DELETE')` untuk update/hapus.

7. **Pengambilan Kolom Dinamis Wajib Lewat `Row` Getter**:
   Saat memakai `req.table(...)` / `tx.table(...)`, ambil kolom lewat getter `Row` (`row.string("name")?`, `row.text("kode_pegawai")?`, `row.int("id")?`, `value_string`, `first_as`, `get_as` dengan `#[serde(deserialize_with = "pakem::serde::trim")]`), **bukan** `row.get("col").and_then(|v| v.as_str()).unwrap_or("").to_string()`.

---

## 🎨 4. Rules untuk View (Blade Engine — `resources/views/`)

1. **Pure Native Blade (Konsisten Tanpa `$`, Opsional `$`)**:
   - File template bertipe `.blade.rs` dan disimpan di bawah folder `resources/views/`.
   - **Gaya Utama (Rust-style tanpa `$`)**: Tulis variabel dan ekspresi tanpa `$` agar konsisten dengan Controller (`{{ title }}`, `{{ user.name }}`, `@if(is_active)`).
   - **Kompatibilitas sintaks `$`**: Tanda `$` (`{{ $title }}`) bersifat **opsional** dan tetap didukung untuk kompatibilitas template lama.
   - Hindari logika bisnis berat di dalam view. View hanya bertugas untuk presentasi data.
2. **Pewarisan Layout**:
   - Selalu gunakan `@extends('layouts.app')`, `@section('content')`, dan `@yield('content')`.
3. **Looping & Kontrol Alur**:
   - Gunakan `@foreach(items as item)` dan manfaatkan objek `loop` (`loop.index`, `loop.first`, `loop.last`).
   - Gunakan `@if`, `@elseif`, `@else`, `@endif`.
   - Gunakan `@auth` / `@guest` untuk kontrol tampilan berbasis status login.
4. **Pipeline Filter**:
   - Manfaatkan operator pipa `|` untuk formatting: `{{ nominal | rupiah }}`, `{{ title | slug | uppercase }}`.
5. **Sandbox & Script Integration**:
   - Delegasikan pemrosesan plugin pihak ketiga dengan `@wasm('plugin', 'func', arg)`.
   - Delegasikan logika skrip dinamis dengan `@eval_is('skrip.is', 'func', arg)`.
6. **Form Security**:
   - Setiap form HTML ber-method `POST` **WAJIB** menyertakan direktif `@csrf`.
   - Gunakan `@method('PUT')` atau `@method('DELETE')` untuk spoofing HTTP method.

---

## ⚙️ 5. Rules untuk Service Layer (`src/app/services/`)

1. **Pemisahan Logika Bisnis**:
   - Tempatkan proses kalkulasi kompleks, pemanggilan API eksternal pihak ketiga, orkestrasi multi-model, atau transaksi bisnis di dalam struct Service.
2. **Desain Service**:
   - Service harus berorientasi domain, asinkron (`async fn`), dan mengembalikan `Result<T, AppError>`.
   - Contoh:

     ```rust
     pub struct OrderService;

     impl OrderService {
         pub async fn checkout(db: &DatabasePool, user_id: i64, cart: Cart) -> Result<Order, AppError> {
             // 1. Validasi stok barang
             // 2. Buat transaksi pesanan
             // 3. Kurangi stok
             // 4. Return Order
         }
     }
     ```

---

## 📦 6. Rules untuk Repository Layer (`src/app/repositories/`)

1. **Abstraksi Data Terstruktur**:
   - Gunakan Repository ketika sebuah modul membutuhkan query SQL kustom yang rumit, agregasi data analitik berskala besar, atau caching bertingkat.
2. **Koneksi Cache Cerdas**:
   - Integrasikan Moka Cache di level repository untuk query-query berat yang sering dibaca namun jarang berubah.

---

## 🚫 7. Larangan Keras (Strict Prohibitions)

1. ❌ **DILARANG** menggunakan `unwrap()` atau `expect()` secara sembarangan di handler yang dapat diakses publik — selalu tangani error dengan operator `?` atau konversikan ke `AppError`.
2. ❌ **DILARANG** menulis query mentah SQL yang rentan SQL Injection atau menggunakan `format!` / interpolasi string untuk merakit SQL — selalu gunakan `Model::native` / `QueryBuilder` (dengan `Column::cast`, `Expr`, `Ident`) atau `DB::raw(db, sql: &'static str, binds)` / `DB::exec` / `on_raw(&'static str, binds)` berparameter (`?` yang otomatis dikompilasi ke `@P1` / `$1`).
3. ❌ **DILARANG** memanggil `mssql_adapter::query_first` / `query_first_params` pada kode baru (`#[deprecated]`); gunakan `Model::native` atau `DB::raw`. Untuk kolom BLOB besar (`Option<Vec<u8>>`), tandai dengan `#[pakem(lazy)]` lalu muat via `.value(Col)` atau `.blob_len(Col)`, dan sajikan gambar lewat `req.image(bytes)` / `data_url(&bytes)`.
4. ❌ **DILARANG** mengembalikan boilerplate Axum mentah di Controller pengguna baru. Selalu tunjukkan pola ergonomis `Request` dan `IntoResponse` / `PakemResult`.
5. ❌ **DILARANG** memasukkan file sementara, log, catatan kerja internal, atau laporan scratch ke git publik — letakkan hanya di `docs/history_pekerjaan/` yang terabaikan oleh `.gitignore`.

---

## 🛡️ 8. Perlindungan Data, Privasi & AI Governance (Vibe Coding Guidelines)

Ketika tim atau developer menggunakan AI Agent (Antigravity, Cursor, Copilot, Windsurf, dsb.) untuk _vibe coding_, pedoman keamanan berikut **WAJIB** dipatuhi:

1. **Gunakan `.gitignore` dan File Ignore Khusus AI (`.aiignore`, `.cursorignore`)**:
   - Pastikan file `.env`, sertifikat (`.pem`, `.key`, `.pfx`), folder dump database (`.sql`, `.dump`), dan isi `storage/` selalu di-ignore agar tidak ikut terindeks atau terbaca oleh context engine AI.
2. **Jangan Pernah Gunakan Data Produksi di Lokal**:
   - Selalu gunakan data dummy via `Model::factory()` atau seeder buatan (`Faker`) saat mengembangkan fitur di lokal, terutama sistem yang menyangkut privasi pengguna, transaksi finansial, atau data sensitif (HIPAA/GDPR/UU PDP).
3. **Atur Mode Persetujuan Agen (Approval Mode / Human-in-the-loop)**:
   - Dilarang mengaktifkan mode auto-run tanpa pengawasan untuk perintah krusial (seperti migrasi database destruktif, penghapusan file/direktori, atau modifikasi file kredensial). Selalu minta persetujuan manual developer sebelum mengeksekusi operasi terminal berisiko.
4. **Cek Pengaturan Privasi Akun AI**:
   - Masuk ke pengaturan akun IDE/AI yang terhubung dan pastikan opsi penyimpanan riwayat (_history retention_) atau penggunaan data kode untuk pelatihan model (_model training / training opt-out_) sudah dinonaktifkan sesuai standar privasi perusahaan.
5. **Gunakan Model Lokal untuk Kode Super Rahasia**:
   - Untuk modul berlisensi tertutup, logika bisnis inti (_core secret IP_), atau perbankan yang tidak boleh meninggalkan intranet lokal, hubungkan IDE dengan model lokal (misal via Ollama atau LM Studio) sehingga seluruh pemrosesan inferensi berjalan 100% di mesin internal.

---

## 🏷️ 9. Aturan Independensi Versi & Pembaruan CHANGELOG Crate (`Independent Versioning & Release Rules`)

Di ekosistem Pakem Framework, **setiap sub-project / crate memiliki siklus rilis, versioning SemVer, dan file `CHANGELOG.md` sendiri secara independen** (tidak lagi dipaksa seragam mengikuti versi framework root).

Bagi seluruh AI Agent dan developer manusia, **WAJIB** mematuhi protokol berikut saat melakukan perubahan dan publikasi:

1. **Wajib Memiliki & Memperbarui `CHANGELOG.md` di Masing-Masing Sub-Project**:
   - `CHANGELOG.md` (root `framework/`) khusus untuk perubahan orkestrasi framework inti `pakem`.
   - `pakem-orm/CHANGELOG.md` untuk perubahan pada engine ORM, `QueryBuilder`, dialek SQL, dan fitur `pakem-orm`.
   - `pakem-derive/CHANGELOG.md` untuk procedural macros (`PakemModel`, `FromRow`, validasi, dan macro derivasi lainnya — menggantikan `pakem-macros`).
   - `pakem-blade/CHANGELOG.md` untuk perubahan pada engine template Blade.
   - `pakem-live/CHANGELOG.md` untuk perbaikan reactive state dan WebSocket engine.
   - `canting/CHANGELOG.md` untuk penambahan/perubahan CLI commands, cloner, dan generator scaffolding.
   - `indonesia-script/CHANGELOG.md` (crate `indonesian-script`) untuk script compiler bahasa Indonesia.
   - `pakem/CHANGELOG.md` (starter `pakem-rs/pakem`) untuk pembaruan template proyek starter, struktur awal aplikasi, dan kalibrasi dependensi starter.
   - `pakem-vscode/CHANGELOG.md` untuk perubahan pada ekstensi VS Code Pakem.

2. **Aturan Evaluasi Sebelum Bump Version & Publish**:
   - **Cek Perubahan Berkas**: Periksa berkas apa saja yang dimodifikasi pada sub-project bersangkutan (`git diff` atau `git log`).
   - **Tentukan SemVer Sesuai Dampak**:
     - **PATCH** (`0.1.X` / `1.0.X`): Perbaikan bug, refactor internal, atau dokumentasi tanpa breaking changes.
     - **MINOR** (`0.X.0` / `1.X.0`): Fitur baru yang backward-compatible.
     - **MAJOR** (`X.0.0`): Breaking changes pada public API crate bersangkutan.
   - **Tulis Riwayat di CHANGELOG Proyek Tersebut Terlebih Dahulu**: Dilarang melakukan bump version pada `Cargo.toml` (atau `package.json` untuk `pakem-vscode`) maupun publish ke `crates.io` tanpa mencatat deskripsi perubahan secara rinci di `CHANGELOG.md` lokal proyek bersangkutan.

3. **Sinkronisasi Tag & Git Release**:
   - Setiap sub-project yang memiliki repositori mandiri (seperti `framework`, `pakem-orm`, `pakem-derive`, `pakem-blade`, `canting`, `pakem` starter, dll.) wajib dibuatkan git tag beranotasi sesuai versi independennya (misal `v0.3.1`, `v1.5.2`) dan menyertakan isi catatan dari `CHANGELOG.md` proyek tersebut pada GitHub Release.

---

---

## 🧩 10. Standar Modul Atomik (`src/modules/<feature>/`) & Dual-Method (`pakem::fluent`)

Setiap fitur baru **WAJIB** menggunakan tata letak modul atomik:

```text
src/modules/<feature>/
├── mod.rs          # Exports & registrasi route
├── dto.rs          # Typed DTO (Metode A) + fragment flatten + JsonMap extra
├── controller.rs   # Layer HTTP tipis (~40 baris/handler, tanpa struct inline, SQL, atau .unwrap())
└── service.rs      # Aturan bisnis, transaksi, dan query database
```

### Memilih Metode A (Typed DTO) vs Metode B (`PakemData`)

| Situasi | Gunakan | Alasan |
| :--- | :--- | :--- |
| Form / API terprediksi (`pk-apotik`, POS, gudang) | **Metode A: Typed DTO (`dto.rs`)** | Paling cepat, akses `dto.field`, autocomplete IDE, kontrak compile-time |
| Mayoritas bertipe + field tambahan opsional | **Metode A Hybrid (`#[serde(flatten)] pub extra: JsonMap`)** | Validasi inti ketat + ekstensi fleksibel |
| JSON sangat dinamis / webhook / array bersarang bebas | **Metode B: `PakemData` (`pakem::fluent`)** | Akses dot-path aman tanpa panic; gunakan `raw_array()` / `raw_chunks()` untuk array besar |

- Setiap DTO publik, field utama, dan fungsi publik di `controller.rs` / `service.rs` **WAJIB** memiliki komentar rustdoc (`///`) dwibahasa (Bahasa Indonesia ramah + English).

---

_Pakem Framework: Keringat performa Rust di balik keindahan dan kemudahan Pakem._
