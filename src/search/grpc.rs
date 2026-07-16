// src/search/grpc.rs

use anyhow::Result;
use common::proto::komp_ac::search::{
    ColumnConstraint, SearchOrder, SearchRequest, SearchResponse, searcher_client::SearcherClient,
};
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
        profile_name: String,
        table_name: Option<String>,
        free_query: String,
        must: Vec<ColumnConstraint>,
        limit: Option<u32>,
        offset: Option<u32>,
        order: Option<SearchOrder>,
    ) -> Result<SearchResponse> {
        let request = tonic::Request::new(SearchRequest {
            profile_name,
            table_name,
            free_query,
            must,
            limit,
            offset,
            order,
        });
        let response = self.client.search(request).await?;
        Ok(response.into_inner())
    }
}
