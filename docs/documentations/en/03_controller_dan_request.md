# 📘 Module 03: Clean Controllers, Requests, Services & the Simplicity Charter

> 🌐 **Language / Bahasa:** [Bahasa Indonesia](../03_controller_dan_request.md) · [English](./03_controller_dan_request.md)

In **Pakem Phase 9**, application code uses only `struct`, `impl`, `async fn`, `.await`, type names, and method calls. Rust's heavier syntax—generics `<>`, manual `&` references, closures `|x|`, lifetimes `'a`, trait bounds, turbofish `::<T>`, and raw Axum extractors—lives inside the core framework and macro expansions.

```text
Request DTO  ──►  Controller     ──►  Service      ──►  Repository      ──►  Model
(#[request])      (#[controller])     (#[service])      (#[repository])      (PakemModel)
```

| Layer | Responsibility | Location |
| --- | --- | --- |
| **Request & Filter** | Declarative input validation (`#[rules]`) & URL query filtering (`#[filter]`) | `src/app/requests/`, `src/app/filters/` |
| **Controller** | Route binding, authorization, calling services, returning `Reply` | `src/app/controllers/` |
| **Service** | Business logic, automatic transactions (`#[transactional]`), audit (`#[audit]`) | `src/app/services/` |
| **Repository** | Structured queries with column whitelisting and pagination | `src/app/repositories/` |
| **Middleware & Provider** | Route interception (`#[middleware]`) & app boot hooks (`#[provider]`) | `src/app/middleware/`, `src/app/providers/` |

---

## 1. Rust in 10 Words (For Newcomers)

You do not need to memorize the entire Rust book to be productive in Pakem. Start with these 10 keywords:

1. `struct` — a data blueprint (like a class without methods).
2. `impl` — the block where you attach functions to a `struct`.
3. `pub` — visible to other files.
4. `fn` — function declaration.
5. `async` — marks a function that can wait on I/O (database/network).
6. `.await` — pauses until an `async` operation finishes.
7. `let` — creates a variable.
8. `String` / `i64` / `bool` — text, integer, and boolean types.
9. `Option` — a value that may be empty (`Some(x)` or `None`).
10. `use` — imports items; in app files, a single `use crate::app::prelude::*;` is enough.

---

## 2. Scaffolding with `canting`

```bash
canting make:crud Post
```

Or generate individual components:

```bash
canting make:request CreatePost
canting make:filter PostFilter
canting make:service PostService
canting make:controller PostController
canting make:middleware AuthMiddleware
```

All generated files conform to the **Pakem Simplicity Charter** and pass `canting lint` with zero warnings.

---

## 3. Clean Controller (`#[controller]`)

Write controllers as plain `impl` blocks annotated with route attributes (`#[get]`, `#[post]`, `#[put]`, `#[delete]`, `#[patch]`) returning `Reply`:

```rust
// src/app/controllers/post_controller.rs
use crate::app::prelude::*;

/// Manages blog post endpoints.
#[controller("/posts")]
impl PostController {
    /// Lists filtered and paginated posts.
    #[get("/")]
    pub async fn index(filter: PostFilter) -> Reply {
        PostRepository::search(filter).await
    }

    /// Shows a single post by `{post}` route-model binding (returns 404 if missing).
    #[get("/{post}")]
    pub async fn show(post: Post) -> Reply {
        post
    }

    /// Creates a new post with HTTP 201 and permission guard.
    #[post("/", status = 201)]
    #[authorize("posts.create")]
    pub async fn store(form: CreatePost) -> Reply {
        PostService::publish(form).await
    }

    /// Deletes a post, checking authorization before binding queries run.
    #[delete("/{post}")]
    #[authorize("posts.delete")]
    pub async fn destroy(post: Post) -> Reply {
        PostService::remove(post).await
    }
}
```

### Under the Hood
- **Ambient Context (`Ctx`)**: Access `db()`, `user()`, `view(...)`, `redirect(...)`, `back()`, and `flash(...)` directly without threading `req` or `&db`.
- **Route-Model Binding**: Parameters matching `{placeholder}` (such as `post: Post`) are automatically fetched and return HTTP 404 when absent.
- **Ordered Authorization**: `#[authorize("...")]` runs **before** route-model binding queries so unauthorized users receive HTTP 403 without leaking record existence. Use `#[can("update", post)]` for post-binding resource policies.
- **Single Tail Expression**: Return values directly without `return` or `Ok(...)`; anything implementing `IntoReply` (`String`, `Model`, `Page<T>`, `Resource`, `Redirect`, `View`, `Result<T, E>`) converts into an HTTP response automatically.

---

## 4. Declarative Validation (`#[request]` & `#[rules]`)

```rust
// src/app/requests/post_request.rs
use crate::app::prelude::*;

/// Payload for creating a post.
#[request]
#[authorize("posts.create")]
pub struct CreatePost {
    #[rules("required|min:5|max:100")]
    pub title: String,

    #[rules("required|min:20")]
    pub content: String,

    #[rules("nullable|exists:categories,id")]
    pub category_id: Option<i64>,
}
```

| Rule | Meaning |
| --- | --- |
| `required` | Must be present and non-empty |
| `nullable` | Allows `None` / empty |
| `min:N` / `max:N` | Minimum or maximum string length or numeric bound |
| `email` / `url` | Valid email or URL format |
| `confirmed` | Must match `<field>_confirmation` |
| `in:a,b,c` | Must match one of the listed values |
| `unique:table,column` | Async database uniqueness check |
| `exists:table,column` | Async foreign-key existence check |

On failure, API requests receive **HTTP 422 JSON**, while web form requests redirect back with flash errors and old input.

---

## 5. URL Filtering, Pagination & Resources (`#[filter]`, `Page`, `Resource`)

```rust
// src/app/filters/post_filter.rs
use crate::app::prelude::*;

/// Query filter for listing posts.
#[filter]
pub struct PostFilter {
    #[filter(op = "like", column = "title")]
    pub search: Option<String>,

    #[filter(op = "eq", column = "category_id")]
    pub category_id: Option<i64>,

    #[filter(sort, allowed = ["created_at", "title"])]
    pub sort: Option<String>,
}
```

Allowed columns and sort keys are strictly whitelisted to prevent SQL column injection. Combine with `Page<T>` for bounded pagination and `#[derive(Resource)]` for clean JSON serialization.

---

## 6. Services, Repositories, Transactions & Audit (`#[service]`, `#[repository]`)

```rust
// src/app/services/post_service.rs
use crate::app::prelude::*;

/// Business logic for publishing posts.
#[service]
impl PostService {
    /// Publishes a post inside a database transaction with audit logging.
    #[transactional]
    #[audit("post.publish")]
    pub async fn publish(form: CreatePost) -> Reply {
        PostRepository::insert(form).await
    }
}
```

- `#[transactional]`: Commits on `Ok`, rolls back on `Err` or panic, and uses savepoints for nested calls.
- `#[audit("action")]`: Records actor (`user()`), IP, action, and timestamp after success.
- Dependency direction: Services call Repositories; Repositories must not call Services (`canting lint` rule `L011`).

---

## 7. Function-Based Middleware & Providers (`#[middleware]`, `#[provider]`)

```rust
// src/app/middleware/request_logger.rs
use crate::app::prelude::*;

/// Logs request execution.
#[middleware]
pub async fn request_logger(next: Next) -> Reply {
    next.run().await
}
```

```rust
// src/app/providers/app_provider.rs
use crate::app::prelude::*;

/// Registers services during application boot.
#[provider]
pub async fn register_app() {
    // Boot initialization
}
```

---

## 8. Simplicity Tooling (`canting lint` & `canting check`)

- **`canting lint`**: Enforces the 11 Simplicity Charter AST rules (`L001`–`L011`) across application code while excluding `core/` and `generated/`. Exemptions use `// pakem:izinkan(CODE) reason` and per-rule severity can be configured in `canting.toml` (`[lint]`).
- **`canting check`**: Wraps `cargo check --message-format=json` and translates common Rust compiler diagnostics (`E0382`, `E0308`, `E0277`, `E0599`, `E0425`, `E0433`, `E0499`, `E0502`, `E0106`) into friendly explanations while preserving unknown diagnostics verbatim.

---

## 9. Stepping Up to Standard Rust (3-Level Ladder)

Pakem never locks you inside macros. Whenever an endpoint needs lower-level control, step up one level:

| Level | When to Use | Style |
| --- | --- | --- |
| **Level 1: Clean Macros (Phase 9)** | 90% of CRUD, validation, authorization, filtering | `#[controller("/posts")]` + `#[get("/")] pub async fn index(filter: PostFilter) -> Reply` |
| **Level 2: Helper Rust (`Request` / `PakemResult`)** | Custom headers, multipart uploads, dynamic query inspection | `pub async fn index(req: Request) -> PakemResult { req.view("posts.index").render().await }` |
| **Level 3: Raw Axum & SQLx (`core/` / `FromContext`)** | Low-level streaming, custom extractors, raw SQL | Direct Axum extractors or `DB::raw(db(), sql, binds)` |

> `#[controller]` also allows `req: Request` as a handler parameter whenever you need a Level 2 escape hatch.

---

## 10. Migrating from Phase 5 to Phase 9

Phase 5 controllers (`req: Request -> PakemResult`, `ValidatedForm<T>`, `ValidatedJson<T>`) **remain fully supported**. Migrate module by module when ready:

1. Replace multi-line imports with `use crate::app::prelude::*;`.
2. Convert `ValidatedForm` / `validator` structs to `#[request]` + `#[rules("...")]`.
3. Add `#[controller("/prefix")]` to `impl ...Controller` and move route definitions to `#[get]`, `#[post]`, `#[put]`, `#[delete]`.
4. Replace `req.id_or_fail()?` + `Model::find(...)` with `post: Post` route-model binding, and replace `PakemResult` with `Reply`.
5. Verify with `canting lint` and `canting check`.
