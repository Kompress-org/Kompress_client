// src/services/auth.rs
use anyhow::{Context, Result};
use common::proto::komp_ac::auth::{
    AuthResponse, ChangePasswordRequest, LoginRequest, LoginResponse, LogoutRequest,
    PasswordOperationResponse, RegisterRequest, ResetUserPasswordRequest,
    RevokeUserSessionsRequest, auth_service_client::AuthServiceClient,
};
use tonic::metadata::MetadataValue;
use tonic::Request;
use tonic::transport::Channel;

#[derive(Clone)]
pub struct AuthClient {
    client: AuthServiceClient<Channel>,
}

fn bearer(auth_token: &str) -> Result<MetadataValue<tonic::metadata::Ascii>> {
    MetadataValue::try_from(format!("Bearer {auth_token}"))
        .context("Failed to encode authorization header")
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

    /// Ends every session of the authenticated user, on every device. The token
    /// stops being accepted the moment this returns, so a caller must clear its
    /// local copy either way -- see `tui::functions::common::logout`.
    pub async fn logout(&mut self, auth_token: &str) -> Result<()> {
        let mut request = Request::new(LogoutRequest {});
        request.metadata_mut().insert("authorization", bearer(auth_token)?);
        self.client.logout(request).await?;
        Ok(())
    }

    /// Ends every session of another user. Requires the struct:user area, and
    /// the target must rank below the caller.
    pub async fn revoke_user_sessions(&mut self, auth_token: &str, username: String) -> Result<()> {
        let mut request = Request::new(RevokeUserSessionsRequest { username });
        request.metadata_mut().insert("authorization", bearer(auth_token)?);
        self.client.revoke_user_sessions(request).await?;
        Ok(())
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
