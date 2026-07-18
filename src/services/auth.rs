// src/services/auth.rs
use anyhow::{Context, Result};
use common::proto::komp_ac::auth::{
    AuthResponse, AuthorizationSnapshot, GetAuthorizationRequest, LoginRequest, LoginResponse,
    RegisterRequest, auth_service_client::AuthServiceClient,
};
use tonic::Request;
use tonic::metadata::MetadataValue;
use tonic::transport::Channel;

#[derive(Clone)]
pub struct AuthClient {
    client: AuthServiceClient<Channel>,
}

impl AuthClient {
    pub async fn new() -> Result<Self> {
        // Kept for backward compatibility; opens a new connection.
        let client = AuthServiceClient::connect("http://[::1]:50051")
            .await
            .context("Failed to connect to auth service")?;
        Ok(Self { client })
    }

    /// Preferred: reuse an existing Channel (from GrpcClient).
    pub async fn with_channel(channel: Channel) -> Result<Self> {
        Ok(Self {
            client: AuthServiceClient::new(channel),
        })
    }

    /// Login user via gRPC.
    pub async fn login(&mut self, identifier: String, password: String) -> Result<LoginResponse> {
        let request = Request::new(LoginRequest {
            identifier,
            password,
        });
        let response = self.client.login(request).await?.into_inner();
        Ok(response)
    }

    /// Registers a new user via gRPC.
    pub async fn register(
        &mut self,
        username: String,
        email: String,
        password: Option<String>,
        password_confirmation: Option<String>,
        role: Option<String>,
        timezone: String,
        phone_country: String,
    ) -> Result<AuthResponse> {
        let request = Request::new(RegisterRequest {
            username,
            email,
            password: password.unwrap_or_default(),
            password_confirmation: password_confirmation.unwrap_or_default(),
            role: role.unwrap_or_default(),
            timezone,
            phone_country,
        });
        let response = self.client.register(request).await?.into_inner();
        Ok(response)
    }

    pub async fn get_authorization(&mut self, access_token: &str) -> Result<AuthorizationSnapshot> {
        let mut request = Request::new(GetAuthorizationRequest {});
        let auth_value = MetadataValue::try_from(format!("Bearer {access_token}"))
            .context("Failed to encode authorization header")?;
        request.metadata_mut().insert("authorization", auth_value);

        let response = self.client.get_authorization(request).await?.into_inner();
        Ok(response)
    }
}
