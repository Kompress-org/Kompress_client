// client/tests/form_request_tests.rs
use rstest::{fixture, rstest};
use client::services::grpc_client::GrpcClient;
use client::state::pages::form::FormState;
use client::state::pages::canvas_state::CanvasState;
use prost_types::Value;
use prost_types::value::Kind;
use std::collections::HashMap;
use tonic::Status;
use tokio::time::{timeout, Duration};
use std::time::{SystemTime, UNIX_EPOCH};

// ========================================================================
// HELPER FUNCTIONS AND UTILITIES
// ========================================================================

/// Generate unique identifiers for test isolation using timestamp
fn generate_unique_id() -> String {
    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    // Ensure we always get a 12-character hex string by padding with zeros
    format!("{:012x}", timestamp % 1_000_000_000_000u128)
}

/// Helper function to create string value
fn create_string_value(s: &str) -> Value {
    Value { 
        kind: Some(Kind::StringValue(s.to_string())) 
    }
}

/// Helper function to create number value
fn create_number_value(n: f64) -> Value {
    Value { 
        kind: Some(Kind::NumberValue(n)) 
    }
}

/// Helper function to create boolean value
fn create_bool_value(b: bool) -> Value {
    Value { 
        kind: Some(Kind::BoolValue(b)) 
    }
}

/// Helper function to create null value
fn create_null_value() -> Value {
    Value { 
        kind: Some(Kind::NullValue(0)) 
    }
}

/// Check if backend is available
async fn is_backend_available() -> bool {
    if std::env::var("SKIP_BACKEND_TESTS").is_ok() {
        return false;
    }
    
    match GrpcClient::new().await {
        Ok(_) => true,
        Err(_) => false,
    }
}

/// Skip test if backend is not available
macro_rules! skip_if_backend_unavailable {
    () => {
        if !is_backend_available().await {
            println!("Backend unavailable - skipping test");
            return;
        }
    };
}

// ========================================================================
// TEST CONTEXT AND FIXTURES
// ========================================================================

#[derive(Clone)]
struct FormTestContext {
    client: GrpcClient,
    profile_name: String,
    table_name: String,
}

impl FormTestContext {
    /// Create test form data for insertion
    fn create_test_form_data(&self) -> HashMap<String, Value> {
        let mut data = HashMap::new();
        data.insert("firma".to_string(), create_string_value("Test Company Ltd"));
        data.insert("telefon".to_string(), create_string_value("+421123456789"));
        data.insert("email".to_string(), create_string_value("test@company.com"));
        data.insert("kz".to_string(), create_string_value("KZ123"));
        data.insert("ulica".to_string(), create_string_value("Test Street 123"));
        data.insert("mesto".to_string(), create_string_value("Test City"));
        data
    }

    /// Create minimal valid form data
    fn create_minimal_form_data(&self) -> HashMap<String, Value> {
        let mut data = HashMap::new();
        data.insert("firma".to_string(), create_string_value("Minimal Company"));
        data
    }

    /// Create form data with invalid fields
    fn create_invalid_form_data(&self) -> HashMap<String, Value> {
        let mut data = HashMap::new();
        data.insert("firma".to_string(), create_string_value("Test Company"));
        data.insert("nonexistent_field".to_string(), create_string_value("Invalid"));
        data
    }

    /// Create form data with type mismatches
    fn create_type_mismatch_data(&self) -> HashMap<String, Value> {
        let mut data = HashMap::new();
        data.insert("firma".to_string(), create_string_value("Test Company"));
        data.insert("age".to_string(), create_string_value("thirty")); // String for number field
        data
    }
}

#[fixture]
async fn form_test_context() -> FormTestContext {
    let client = GrpcClient::new()
        .await
        .expect("Failed to create gRPC client for test");
    
    let unique_id = generate_unique_id();
    let profile_name = format!("test_profile_{}", unique_id);
    let table_name = format!("test_table_{}", unique_id);

    FormTestContext {
        client,
        profile_name,
        table_name,
    }
}

#[fixture]
async fn populated_test_context() -> FormTestContext {
    let mut context = form_test_context().await;
    
    // Pre-populate with test data if backend is available
    if is_backend_available().await {
        let test_data = context.create_test_form_data();
        let _ = context.client.post_table_data(
            context.profile_name.clone(),
            context.table_name.clone(),
            test_data,
        ).await;
    }
    
    context
}

include!("form_request_tests2.rs");
