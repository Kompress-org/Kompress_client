// src/services/grpc_client.rs

use tonic::transport::Channel;
use common::proto::multieko2::adresar::adresar_client::AdresarClient;
use common::proto::multieko2::adresar::{AdresarResponse, PostAdresarRequest, PutAdresarRequest};
use common::proto::multieko2::common::{CountResponse, PositionRequest, Empty};
use common::proto::multieko2::table_structure::table_structure_service_client::TableStructureServiceClient;
// Import the new request type for table structure
use common::proto::multieko2::table_structure::{TableStructureResponse, GetTableStructureRequest};
use common::proto::multieko2::table_definition::{
    table_definition_client::TableDefinitionClient,
    ProfileTreeResponse, PostTableDefinitionRequest, TableDefinitionResponse,
};
use common::proto::multieko2::table_script::{
    table_script_client::TableScriptClient,
    PostTableScriptRequest, TableScriptResponse,
};
use anyhow::Result;

#[derive(Clone)]
pub struct GrpcClient {
    adresar_client: AdresarClient<Channel>,
    table_structure_client: TableStructureServiceClient<Channel>,
    table_definition_client: TableDefinitionClient<Channel>,
    table_script_client: TableScriptClient<Channel>,
}

impl GrpcClient {
    pub async fn new() -> Result<Self> {
        let adresar_client = AdresarClient::connect("http://[::1]:50051").await?;
        let table_structure_client = TableStructureServiceClient::connect("http://[::1]:50051").await?;
        let table_definition_client = TableDefinitionClient::connect("http://[::1]:50051").await?;
        let table_script_client = TableScriptClient::connect("http://[::1]:50051").await?;

        Ok(Self {
            adresar_client,
            table_structure_client,
            table_definition_client,
            table_script_client,
        })
    }

    pub async fn get_adresar_count(&mut self) -> Result<u64> {
        let request = tonic::Request::new(Empty::default());
        let response: CountResponse = self.adresar_client.get_adresar_count(request).await?.into_inner();
        Ok(response.count as u64)
    }

    pub async fn get_adresar_by_position(&mut self, position: u64) -> Result<AdresarResponse> {
        let request = tonic::Request::new(PositionRequest { position: position as i64 });
        let response: AdresarResponse = self.adresar_client.get_adresar_by_position(request).await?.into_inner();
        Ok(response)
    }

    pub async fn post_adresar(&mut self, request: PostAdresarRequest) -> Result<tonic::Response<AdresarResponse>> {
        let request = tonic::Request::new(request);
        let response = self.adresar_client.post_adresar(request).await?;
        Ok(response)
    }

    pub async fn put_adresar(&mut self, request: PutAdresarRequest) -> Result<tonic::Response<AdresarResponse>> {
        let request = tonic::Request::new(request);
        let response = self.adresar_client.put_adresar(request).await?;
        Ok(response)
    }

    // Updated get_table_structure method
    pub async fn get_table_structure(
        &mut self,
        profile_name: String,
        table_name: String,
    ) -> Result<TableStructureResponse> {
        // Create the new request type
        let grpc_request = GetTableStructureRequest {
            profile_name,
            table_name,
        };
        let request = tonic::Request::new(grpc_request);
        // Call the new gRPC method
        let response = self.table_structure_client.get_table_structure(request).await?;
        Ok(response.into_inner())
    }

    pub async fn get_profile_tree(&mut self) -> Result<ProfileTreeResponse> {
        let request = tonic::Request::new(Empty::default());
        let response = self.table_definition_client.get_profile_tree(request).await?;
        Ok(response.into_inner())
    }

    pub async fn post_table_definition(&mut self, request: PostTableDefinitionRequest) -> Result<TableDefinitionResponse> {
        let tonic_request = tonic::Request::new(request);
        let response = self.table_definition_client.post_table_definition(tonic_request).await?;
        Ok(response.into_inner())
    }

    pub async fn post_table_script(&mut self, request: PostTableScriptRequest) -> Result<TableScriptResponse> {
        let tonic_request = tonic::Request::new(request);
        let response = self.table_script_client.post_table_script(tonic_request).await?;
        Ok(response.into_inner())
    }
}
