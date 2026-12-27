use client::pages::import_export::import::data::ImportData;
use client::pages::import_export::import::logic::import_csv;
use client::services::auth::AuthClient;
use client::services::grpc_client::GrpcClient;
use common::proto::kompress::table_definition::ProfileTreeResponse;
use common::proto::kompress::table_definition::{ColumnDefinition, PostTableDefinitionRequest};
use std::fs::File;
use std::io::{BufWriter, Write};
use std::time::{SystemTime, UNIX_EPOCH};

const DEFAULT_IMPORT_ROWS: usize = 3_000;

fn unique_suffix() -> String {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("system clock should be after epoch")
        .as_nanos()
        .to_string()
}

async fn admin_client() -> anyhow::Result<GrpcClient> {
    let mut client = GrpcClient::new().await?;
    let mut auth = AuthClient::with_channel(client.channel()).await?;
    let suffix = unique_suffix();
    let username = format!("import_admin_{suffix}");
    let email = format!("{username}@example.test");
    let password = "import-test-password";

    auth.register(
        username.clone(),
        email,
        Some(password.to_string()),
        Some(password.to_string()),
        "UTC".to_string(),
        "SK".to_string(),
    )
    .await?;
    let login = auth.login(username, password.to_string()).await?;
    client.set_auth_token(Some(login.access_token));
    Ok(client)
}

fn write_csv(path: &std::path::Path, profile_name: &str, row_count: usize) -> anyhow::Result<()> {
    let file = File::create(path)?;
    let mut writer = BufWriter::new(file);

    writeln!(writer, "{profile_name}")?;
    writeln!(writer, "name")?;
    for index in 0..row_count {
        writeln!(writer, "row_{index}")?;
    }
    writer.flush()?;
    Ok(())
}

#[tokio::test]
#[ignore = "requires a live kompress server on localhost:50051"]
async fn imports_more_than_one_chunk() -> anyhow::Result<()> {
    let row_count = std::env::var("IMPORT_LARGE_CSV_ROWS")
        .ok()
        .and_then(|value| value.parse::<usize>().ok())
        .unwrap_or(DEFAULT_IMPORT_ROWS);
    let mut client = admin_client().await?;
    let suffix = unique_suffix();
    let profile_name = format!("import_profile_{suffix}");
    let table_name = format!("import_table_{suffix}");

    client
        .post_table_definition(PostTableDefinitionRequest {
            profile_name: profile_name.clone(),
            table_name: table_name.clone(),
            columns: vec![ColumnDefinition {
                link_mode: 0,
                quantity_ledger: false,
                boolean_ledger: 0,
                name: "name".to_string(),
                field_type: "text".to_string(),
                rounding: 0,
                currency: String::new(),
                required: false,
                unique: false,
                linked_value: None,
                row_currency: None,
                exchange_rate: None,
                link_conditions: Vec::new(),
                ledger_postings: Vec::new(),
                child_reference: None,
                accounting: None,
            }],
            indexes: Vec::new(),
            row_display_columns: Vec::new(),
            accounting_currency: "EUR".to_string(),
            rate_source_id: String::new(),
            foreign_currencies: Vec::new(),
            global: false,
            generated_aliases: Vec::new(),
        })
        .await?;

    let csv_path = std::env::temp_dir().join(format!("{profile_name}_{table_name}.csv"));
    write_csv(&csv_path, &profile_name, row_count)?;

    let mut import_state = ImportData::new(profile_name.clone(), table_name.clone());
    import_state.csv_path = csv_path.to_string_lossy().to_string();
    let mut profile_tree = ProfileTreeResponse::default();

    let message = import_csv(&mut import_state, &mut profile_tree, &mut client).await?;
    let count = client
        .get_table_data_count(profile_name.clone(), table_name.clone())
        .await?;

    println!("import message: {message}");
    println!(
        "import progress rows: {}",
        import_state.progress.rows_imported
    );
    println!("server row count: {count}");

    assert_eq!(import_state.progress.rows_imported, row_count);
    assert_eq!(count, row_count as u64);

    let _ = std::fs::remove_file(csv_path);
    Ok(())
}
