// src/services/auth.rs
use anyhow::{Context, Result};
use common::proto::komp_ac::auth::{
    AuthResponse, ChangePasswordRequest, LoginRequest, LoginResponse, PasswordOperationResponse,
    RegisterRequest, ResetUserPasswordRequest,
    auth_service_client::AuthServiceClient,
};
use tonic::metadata::MetadataValue;
use tonic::Request;
use tonic::transport::Channel;

#[derive(Clone)]
pub struct AuthClient {
    client: AuthServiceClient<Channel>,
}

impl AuthClient {
    pub async fn new() -> Result<Self> {
        // Kept for backward compatibility; opens a new connection.
        let client = AuthServiceClient::connect(super::grpc_endpoint())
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
        timezone: String,
        phone_country: String,
    ) -> Result<AuthResponse> {
        let request = Request::new(RegisterRequest {
            username,
            email,
            password: password.unwrap_or_default(),
            password_confirmation: password_confirmation.unwrap_or_default(),
            timezone,
            phone_country,
        });
        let response = self.client.register(request).await?.into_inner();
        Ok(response)
    }

    /// Changes the authenticated user's password. The server verifies the
    /// current one; it may be empty for a freshly seeded admin/superadmin
    /// account that has never had a password set.
    pub async fn change_password(
        &mut self,
        auth_token: &str,
        current_password: String,
        new_password: String,
        new_password_confirmation: String,
    ) -> Result<PasswordOperationResponse> {
        let mut request = Request::new(ChangePasswordRequest {
            current_password,
            new_password,
            new_password_confirmation,
        });
        let auth_value = MetadataValue::try_from(format!("Bearer {auth_token}"))
            .context("Failed to encode authorization header")?;
        request.metadata_mut().insert("authorization", auth_value);
        let response = self.client.change_password(request).await?.into_inner();
        Ok(response)
    }

    pub async fn reset_user_password(
        &mut self,
        auth_token: &str,
        username: String,
        new_password: String,
        new_password_confirmation: String,
    ) -> Result<PasswordOperationResponse> {
        let mut request = Request::new(ResetUserPasswordRequest {
            username,
            new_password,
            new_password_confirmation,
        });
        let auth_value = MetadataValue::try_from(format!("Bearer {auth_token}"))
            .context("Failed to encode authorization header")?;
        request.metadata_mut().insert("authorization", auth_value);
        Ok(self.client.reset_user_password(request).await?.into_inner())
    }
}
