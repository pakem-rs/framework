use clap::{Parser, Subcommand};
use pakem::cli;

#[derive(Parser)]
#[command(name = "pakem")]
#[command(about = "Pakem Framework CLI", long_about = None)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Create a new Pakem project
    #[command(name = "new")]
    New {
        /// Name of the project
        name: String,
        /// Database engine to configure: sqlite, postgres, mysql, all [default: sqlite]
        #[arg(short, long, default_value = "sqlite")]
        db: String,
    },
    /// Generate a new controller
    #[command(name = "make:controller")]
    MakeController {
        /// Name of the controller (e.g. UserController)
        name: String,
    },
    /// Generate a new model
    #[command(name = "make:model")]
    MakeModel {
        /// Name of the model (e.g. Product)
        name: String,
    },
    /// Generate a new migration
    #[command(name = "make:migration")]
    MakeMigration {
        /// Name of the migration (e.g. create_products_table)
        name: String,
    },
    /// Generate a new background job
    #[command(name = "make:job")]
    MakeJob {
        /// Name of the job (e.g. SendEmailJob)
        name: String,
    },
    /// Generate a new Pakem Live reactive component
    #[command(name = "make:live")]
    MakeLive {
        /// Name of the live component (e.g. Counter)
        name: String,
    },
    /// Generate a new request for validation
    #[command(name = "make:request")]
    MakeRequest {
        /// Name of the request (e.g. StoreUserRequest)
        name: String,
    },
    /// Generate a new service class
    #[command(name = "make:service")]
    MakeService {
        /// Name of the service (e.g. UserService)
        name: String,
    },
    /// Start the HTTP server
    #[command(name = "serve")]
    Serve,
    /// Watch for changes and auto-reload the server
    #[command(name = "watch")]
    Watch,
    /// Generate a full CRUD scaffolding (Model, Controller, Migration, Views)
    #[command(name = "make:crud")]
    MakeCrud {
        /// Name of the entity (e.g. Patient)
        name: String,
        /// Fields for the entity (e.g. name:string price:integer)
        #[arg(num_args = 0..)]
        fields: Vec<String>,
    },
    /// Generate a full Authentication scaffolding (Register, Login, Views)
    #[command(name = "make:auth")]
    MakeAuth,
    /// Run all pending database migrations
    #[command(name = "migrate")]
    Migrate,
    /// Check the status of database migrations
    #[command(name = "migrate:status")]
    MigrateStatus,
    /// Rollback the last applied migration
    #[command(name = "migrate:rollback")]
    MigrateRollback,
    /// Seed the database with records
    #[command(name = "db:seed")]
    DbSeed,
    /// Generate a new seeder
    #[command(name = "make:seeder")]
    MakeSeeder {
        /// Name of the seeder (e.g. UserSeeder)
        name: String,
    },
    /// Generate a new factory
    #[command(name = "make:factory")]
    MakeFactory {
        /// Name of the factory (e.g. UserFactory)
        name: String,
    },
    /// Start an interactive REPL session
    #[command(name = "tinker")]
    Tinker,
    /// Generate Dockerfile and docker-compose.yml
    #[command(name = "make:docker")]
    MakeDocker,
    /// Generate Nginx configuration
    #[command(name = "make:nginx")]
    MakeNginx,
    /// Generate Supervisor configuration
    #[command(name = "make:supervisor")]
    MakeSupervisor,
    /// Set the application encryption key (APP_KEY)
    #[command(name = "key:generate")]
    KeyGenerate {
        /// Display the key instead of modifying files
        #[arg(long)]
        show: bool,

        /// Force the operation to run when in production
        #[arg(long)]
        force: bool,
    },
    /// Create a symbolic link from "public/storage" to "storage/app/public"
    #[command(name = "storage:link")]
    StorageLink,
    /// Run full backup (Database & Storage)
    #[command(name = "backup:run")]
    BackupRun,
    /// Generate a new WASM plugin starter crate in plugins/<name>
    #[command(name = "plugin:new")]
    PluginNew {
        /// Name of the plugin (e.g. rupiah, markdown, sensor)
        name: String,
    },
    /// Compile WASM plugin crate(s) to target wasm32 and copy to plugins/<name>.wasm
    #[command(name = "plugin:build")]
    PluginBuild {
        /// Name of the plugin (optional, builds all if omitted)
        name: Option<String>,
    },
    /// List all installed WASM plugins and Indonesian Script files
    #[command(name = "plugin:list")]
    PluginList,
    /// Clean build artifacts, target cache, and temporary files
    #[command(name = "clean")]
    Clean {
        /// Force full clean (cargo clean) instead of smart sweep
        #[arg(long)]
        purge: bool,
    },
    /// Generate an atomic feature module (src/modules/<feature>/{mod,dto,controller,service}.rs)
    #[command(name = "make:module")]
    MakeModule {
        /// Feature name (snake_case or PascalCase)
        name: String,
        /// Payload mode: dto (Method A) or dynamic (Method B PakemData)
        #[arg(long, default_value = "dto")]
        mode: String,
        /// Overwrite existing files if present
        #[arg(long)]
        force: bool,
    },
    /// Export pakem-manifest.json or pakem-manifest.md from the project
    #[command(name = "manifest")]
    Manifest {
        /// Output file path (default: pakem-manifest.json or pakem-manifest.md)
        #[arg(short, long)]
        out: Option<String>,
        /// Output format: json or md
        #[arg(short, long, default_value = "json")]
        format: String,
        /// Pretty-print JSON output
        #[arg(long)]
        pretty: bool,
    },
    /// Run read-only project diagnostics (cargo, env, blade, manifest, i18n, safety, flow)
    #[cfg(feature = "blade")]
    #[command(name = "doctor")]
    Doctor {
        #[arg(long, default_value = ".")]
        path: String,
        #[arg(long, default_value = "human")]
        format: String,
        #[arg(long)]
        strict: bool,
        #[arg(long)]
        skip: Option<String>,
        #[arg(long, default_value = "pakem-manifest.json")]
        manifest: String,
    },
    /// Start the read-only Pakem MCP stdio server for AI agents
    #[cfg(feature = "blade")]
    #[command(name = "mcp")]
    Mcp {
        #[arg(long, default_value = ".")]
        root: String,
        #[arg(long, default_value = "pakem-manifest.json")]
        manifest: String,
        #[arg(long, default_value_t = 65_536)]
        max_output_bytes: usize,
        #[arg(long)]
        check_config: bool,
    },
    /// Build hash-busted static assets and generate pakem-assets.json
    #[cfg(feature = "blade")]
    #[command(name = "assets:build")]
    AssetsBuild {
        #[arg(long = "in", default_value = "resources/assets")]
        input: String,
        #[arg(long = "out", default_value = "public/build")]
        output: String,
        #[arg(long, default_value = "pakem-assets.json")]
        manifest: String,
        #[arg(long, default_value = "/build")]
        prefix: String,
        #[arg(long)]
        clean: bool,
    },
    /// Seed pakem_sequences from the maximum numeric value of an existing column
    #[cfg(feature = "blade")]
    #[command(name = "number:seed")]
    NumberSeed {
        name: String,
        #[arg(long)]
        from: String,
        #[arg(long, default_value = "")]
        scope: String,
        #[arg(short, long)]
        yes: bool,
    },
}

#[tokio::main]
async fn main() {
    dotenvy::dotenv().ok();
    let cli = Cli::parse();

    match cli.command {
        Commands::New { name, db } => {
            cli::handle_new(&name, &db).await;
        }
        Commands::MakeController { name } => {
            cli::handle_make_controller(&name).await;
        }
        Commands::MakeModel { name } => {
            cli::handle_make_model(&name).await;
        }
        Commands::MakeMigration { name } => {
            cli::handle_make_migration(&name).await;
        }
        Commands::MakeJob { name } => {
            cli::handle_make_job(&name).await;
        }
        Commands::MakeLive { name } => {
            cli::handle_make_live(&name).await;
        }
        Commands::MakeRequest { name } => {
            cli::handle_make_request(&name).await;
        }
        Commands::MakeService { name } => {
            cli::handle_make_service(&name).await;
        }
        Commands::MakeCrud { name, fields } => {
            cli::handle_make_crud(&name, fields).await;
        }
        Commands::MakeAuth => {
            cli::handle_make_auth().await;
        }
        Commands::Migrate => {
            println!("🔄 Running migrations via cargo...");
            let _ = std::process::Command::new("cargo")
                .arg("run")
                .arg("--")
                .arg("migrate")
                .status();
        }
        Commands::MigrateStatus => {
            let _ = std::process::Command::new("cargo")
                .arg("run")
                .arg("--")
                .arg("migrate:status")
                .status();
        }
        Commands::MigrateRollback => {
            let _ = std::process::Command::new("cargo")
                .arg("run")
                .arg("--")
                .arg("migrate:rollback")
                .status();
        }
        Commands::DbSeed => {
            println!("🌱 Seeding database via cargo...");
            let _ = std::process::Command::new("cargo")
                .arg("run")
                .arg("--")
                .arg("db:seed")
                .status();
        }
        Commands::MakeSeeder { name } => {
            cli::handle_make_seeder(&name).await;
        }
        Commands::MakeFactory { name } => {
            cli::handle_make_factory(&name).await;
        }
        Commands::Tinker => {
            println!("🔍 Starting Tinker via cargo...");
            let _ = std::process::Command::new("cargo")
                .arg("run")
                .arg("--")
                .arg("tinker")
                .status();
        }
        Commands::MakeDocker => {
            cli::handle_make_docker().await;
        }
        Commands::MakeNginx => {
            cli::handle_make_nginx().await;
        }
        Commands::MakeSupervisor => {
            cli::handle_make_supervisor().await;
        }
        Commands::BackupRun => {
            cli::handle_backup().await;
        }
        Commands::KeyGenerate { show, force } => {
            cli::handle_key_generate(show, force);
        }
        Commands::StorageLink => {
            cli::handle_storage_link();
        }
        Commands::Serve => {
            println!("🚀 Starting Pakem Server...");
            let mut child = std::process::Command::new("cargo")
                .arg("run")
                .spawn()
                .expect("Failed to start server");

            let _ = child.wait();
        }
        Commands::Watch => {
            println!("👀 Pakem is watching your code... (Auto-reload enabled)");
            let mut child = std::process::Command::new("cargo")
                .arg("watch")
                .arg("-x")
                .arg("run")
                .spawn()
                .expect("Failed to start cargo-watch. Make sure it's installed: cargo install cargo-watch");

            let _ = child.wait();
        }
        Commands::PluginNew { name } => {
            cli::handle_plugin_new(&name).await;
        }
        Commands::PluginBuild { name } => {
            cli::handle_plugin_build(name.as_deref()).await;
        }
        Commands::PluginList => {
            cli::handle_plugin_list().await;
        }
        Commands::Clean { purge } => {
            cli::handle_clean(purge).await;
        }
        Commands::MakeModule { name, mode, force } => {
            if let Err(e) = handle_make_module(&name, &mode, force) {
                eprintln!("❌ {e}");
                std::process::exit(1);
            }
        }
        Commands::Manifest {
            out,
            format,
            pretty,
        } => {
            if let Err(e) = handle_manifest(out.as_deref(), &format, pretty) {
                eprintln!("❌ {e}");
                std::process::exit(1);
            }
        }
        #[cfg(feature = "blade")]
        Commands::Doctor {
            path,
            format,
            strict,
            skip,
            manifest,
        } => {
            use pakem::cli_tools::doctor;
            let fmt = match doctor::OutputFormat::parse(&format) {
                Ok(f) => f,
                Err(e) => {
                    eprintln!("❌ {e}");
                    std::process::exit(3);
                }
            };
            let skip_vec = skip
                .map(|s| s.split(',').map(|x| x.trim().to_string()).collect())
                .unwrap_or_default();
            let opts = doctor::DoctorOptions {
                path: std::path::PathBuf::from(path),
                format: fmt,
                strict,
                skip: skip_vec,
                manifest,
            };
            match doctor::run_doctor(&opts).and_then(|r| opts.format_output(&r)) {
                Ok((out, code)) => {
                    println!("{out}");
                    std::process::exit(code);
                }
                Err(e) => {
                    eprintln!("❌ {e}");
                    std::process::exit(3);
                }
            }
        }
        #[cfg(feature = "blade")]
        Commands::Mcp {
            root,
            manifest,
            max_output_bytes,
            check_config,
        } => {
            use pakem::cli_tools::mcp;
            let server = match mcp::McpServer::new(mcp::McpServerConfig {
                root: std::path::PathBuf::from(root),
                manifest,
                max_output_bytes,
            }) {
                Ok(s) => s,
                Err(e) => {
                    eprintln!("❌ {e}");
                    std::process::exit(2);
                }
            };
            if check_config {
                match server.check_config().await {
                    Ok(summary) => {
                        eprintln!("{summary}");
                        std::process::exit(0);
                    }
                    Err(e) => {
                        eprintln!("❌ {e}");
                        std::process::exit(2);
                    }
                }
            } else if let Err(e) = server.serve_stdio().await {
                eprintln!("❌ {e}");
                std::process::exit(2);
            }
        }
        #[cfg(feature = "blade")]
        Commands::AssetsBuild {
            input,
            output,
            manifest,
            prefix,
            clean,
        } => {
            use pakem::cli_tools::assets;
            let opts = assets::AssetBuildOptions {
                input_dir: std::path::PathBuf::from(input),
                output_dir: std::path::PathBuf::from(output),
                manifest_name: manifest,
                public_prefix: prefix,
                clean,
            };
            match assets::build_assets(&opts) {
                Ok(summary) => {
                    let kib = (summary.total_bytes as f64) / 1024.0;
                    println!(
                        "✔ Built {} assets ({:.1} KiB) -> {}",
                        summary.count,
                        kib,
                        summary.manifest_path.display()
                    );
                }
                Err(e) => {
                    eprintln!("❌ {e}");
                    std::process::exit(1);
                }
            }
        }
        #[cfg(feature = "blade")]
        Commands::NumberSeed {
            name,
            from,
            scope,
            yes,
        } => {
            if let Err(e) =
                pakem::cli_tools::number_seed::run_number_seed(&name, &from, &scope, yes).await
            {
                eprintln!("❌ {e}");
                std::process::exit(1);
            }
        }
    }
}

fn handle_make_module(feature: &str, mode: &str, force: bool) -> Result<(), String> {
    let mut snake = String::new();
    let mut prev_us = false;
    for ch in feature.trim().chars() {
        if ch.is_ascii_alphanumeric() {
            if ch.is_ascii_uppercase() && !snake.is_empty() && !prev_us {
                snake.push('_');
            }
            snake.push(ch.to_ascii_lowercase());
            prev_us = false;
        } else if !snake.is_empty() && !prev_us {
            snake.push('_');
            prev_us = true;
        }
    }
    let snake = snake.trim_matches('_').to_string();
    if snake.is_empty() {
        return Err("Nama modul tidak valid".to_string());
    }
    let pascal: String = snake
        .split('_')
        .filter(|s| !s.is_empty())
        .map(|p| {
            let mut cs = p.chars();
            match cs.next() {
                Some(f) => f.to_ascii_uppercase().to_string() + cs.as_str(),
                None => String::new(),
            }
        })
        .collect();
    let mode_norm = mode.trim().to_ascii_lowercase();
    if mode_norm != "dto" && mode_norm != "dynamic" {
        return Err(format!("Mode '{mode}' tidak dikenal. Gunakan `dto` atau `dynamic`."));
    }

    let dir = std::path::Path::new("src").join("modules").join(&snake);
    std::fs::create_dir_all(&dir).map_err(|e| format!("Gagal membuat folder: {e}"))?;
    let files: [(&str, String); 4] = if mode_norm == "dto" {
        [
            ("mod.rs", format!("//! Modul atomik `{snake}` (Metode A — Typed DTO).\n\npub mod controller;\npub mod dto;\npub mod service;\n")),
            ("dto.rs", format!("use pakem::prelude::*;\nuse serde::{{Deserialize, Serialize}};\n\n#[derive(Debug, Deserialize)]\npub struct {pascal}RequestDto {{\n    pub name: String,\n    #[serde(flatten)]\n    pub extra: JsonMap,\n}}\n\n#[derive(Debug, Serialize)]\npub struct {pascal}ResponseDto {{\n    pub id: String,\n    pub status: &'static str,\n}}\n")),
            ("controller.rs", format!("use super::dto::{{{pascal}RequestDto, {pascal}ResponseDto}};\nuse super::service;\nuse pakem::prelude::*;\n\npub async fn store(req: Request, dto: {pascal}RequestDto) -> PakemResult<Response> {{\n    let id = service::store(req.db(), &dto).await?;\n    Ok(Json({pascal}ResponseDto {{ id, status: \"ok\" }}).into_response())\n}}\n")),
            ("service.rs", format!("use super::dto::{pascal}RequestDto;\nuse pakem::prelude::*;\n\npub async fn store(_db: &DatabasePool, dto: &{pascal}RequestDto) -> PakemResult<String> {{\n    Ok(format!(\"{snake}-{{}}\", dto.name))\n}}\n")),
        ]
    } else {
        [
            ("mod.rs", format!("//! Modul atomik `{snake}` (Metode B — `PakemData`).\n\npub mod controller;\npub mod dto;\npub mod service;\n")),
            ("dto.rs", format!("use serde::Serialize;\n\n#[derive(Debug, Serialize)]\npub struct {pascal}ResponseDto {{\n    pub total_item: usize,\n    pub status: &'static str,\n}}\n")),
            ("controller.rs", format!("use super::dto::{pascal}ResponseDto;\nuse super::service;\nuse pakem::prelude::*;\n\npub async fn store(req: Request, payload: JsonValue) -> PakemResult<Response> {{\n    let data = PakemData::from(payload);\n    let total_item = service::process_dynamic(req.db(), &data).await?;\n    Ok(Json({pascal}ResponseDto {{ total_item, status: \"ok\" }}).into_response())\n}}\n")),
            ("service.rs", format!("use pakem::prelude::*;\n\npub async fn process_dynamic(_db: &DatabasePool, data: &PakemData) -> PakemResult<usize> {{\n    let mut total = 0usize;\n    for batch in data.raw_chunks(\"items\", 50) {{\n        total += batch.len();\n    }}\n    Ok(total)\n}}\n")),
        ]
    };

    for (name, _) in &files {
        let target = dir.join(name);
        if target.exists() && !force {
            return Err(format!("File '{}' sudah ada. Gunakan `--force` untuk menimpa.", target.display()));
        }
    }
    for (name, content) in files {
        std::fs::write(dir.join(name), content)
            .map_err(|e| format!("Gagal menulis '{}': {e}", name))?;
    }
    println!("✔ Modul atomik dibuat: {}", dir.display());
    Ok(())
}

fn handle_manifest(out: Option<&str>, format: &str, pretty: bool) -> Result<(), String> {
    let fmt = format.trim().to_ascii_lowercase();
    let is_md = fmt == "md" || fmt == "markdown";
    if fmt != "json" && !is_md {
        return Err(format!("Format '{format}' tidak dikenal. Gunakan `json` atau `md`."));
    }
    let out_path = out.unwrap_or(if is_md {
        "pakem-manifest.md"
    } else {
        "pakem-manifest.json"
    });
    let mut args = vec![
        "run", "--quiet", "--features", "pakem/manifest", "--", "--manifest", "--out", out_path,
    ];
    if is_md {
        args.push("--md");
    }
    if pretty {
        args.push("--pretty");
    }
    let status = std::process::Command::new("cargo")
        .args(&args)
        .env("PAKEM_EXPORT_MANIFEST", out_path)
        .env("PAKEM_EXPORT_FORMAT", if is_md { "md" } else { "json" })
        .env("PAKEM_EXPORT_PRETTY", if pretty { "1" } else { "0" })
        .status()
        .map_err(|e| format!("Gagal menjalankan cargo run: {e}"))?;
    if !status.success() || !std::path::Path::new(out_path).exists() {
        return Err(format!("Ekspor manifest ke '{out_path}' gagal."));
    }
    println!("✔ Manifest berhasil ditulis ke {out_path}");
    Ok(())
}
