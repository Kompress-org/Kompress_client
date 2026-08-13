// src/search/grpc.rs

use anyhow::Result;
use common::proto::komp_ac::search::{
    SearchCountResponse, SearchRequest, SearchResponse, searcher_client::SearcherClient,
};
use tonic::Request;
use tonic::transport::Channel;

/// Internal search gRPC wrapper
#[derive(Clone)]
pub struct SearchGrpc {
    client: SearcherClient<Channel>,
}

impl SearchGrpc {
    pub fn new(channel: Channel) -> Self {
        Self {
            client: SearcherClient::new(channel),
        }
    }

    pub async fn search(
        &mut self,
        request: Request<SearchRequest>,
    ) -> Result<SearchResponse> {
        let response = self.client.search(request).await?;
        Ok(response.into_inner())
    }

    pub async fn count(
        &mut self,
        request: Request<SearchRequest>,
    ) -> Result<SearchCountResponse> {
        let response = self.client.count(request).await?;
        Ok(response.into_inner())
    }
}
